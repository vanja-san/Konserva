mod background;
mod screens;
mod status_bar;
mod title_bar;
mod toasts;
mod updates;
mod window;

use std::time::Duration;

use egui::{Frame, Margin, Panel};
use sysinfo::System;

use crate::i18n::{Lang, t};
use crate::model::{AppConfig, Server, ThemeMode};
use crate::process::ProcessManager;
use crate::store;
use crate::theme::{self, Palette};
use crate::update::AvailableUpdate;

use screens::{CreateForm, ModsUi, PendingModDelete, PropertiesState, ServerSettingsUi, SettingsUi};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Screen {
    Servers,
    CreateServer,
    ServerDetail(String),
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Success,
    Error,
    Warning,
    Info,
}

#[derive(Clone)]
pub struct Toast {
    pub kind: ToastKind,
    pub text: String,
    pub created: f64,
}

pub struct App {
    pub config: AppConfig,
    pub servers: Vec<Server>,
    pub lang: Lang,
    pub palette: Palette,
    pub screen: Screen,
    pub search: String,
    pub sort_idx: usize,
    pub filter_idx: usize,
    pub create_form: CreateForm,
    /// Active tab on the server detail page (0 console, 1 addons, 2 settings, 3 properties).
    pub detail_tab: usize,
    /// Command typed into the console input on the server page.
    pub console_input: String,
    pub properties: PropertiesState,
    pub mods_ui: ModsUi,
    pub server_settings_ui: ServerSettingsUi,
    pub settings_ui: SettingsUi,
    pub processes: ProcessManager,
    /// Set when the window closes so auto-restart does not fight shutdown.
    pub(super) exiting: bool,
    /// Server id awaiting delete confirmation.
    pub pending_delete: Option<String>,
    /// Mod awaiting delete confirmation.
    pub pending_mod_delete: Option<PendingModDelete>,
    /// (server id, edited name) while renaming on the detail page.
    pub renaming: Option<(String, String)>,
    pub(super) runtime: tokio::runtime::Runtime,
    pub(super) bg_tx: tokio::sync::mpsc::UnboundedSender<crate::events::BgMsg>,
    pub(super) bg_rx: tokio::sync::mpsc::UnboundedReceiver<crate::events::BgMsg>,
    pub(super) http: reqwest::Client,
    pub(super) toasts: Vec<Toast>,
    pub update_available: Option<AvailableUpdate>,
    pub update_checking: bool,
    pub(super) update_check_manual: bool,
    /// Progress and status line while an update is being downloaded/applied.
    pub update_applying: Option<(f32, String)>,
    pub(super) update_checked_once: bool,
    pub(super) last_check_attempt: Option<chrono::DateTime<chrono::Utc>>,
    pub(super) in_tray: bool,
    pub(super) restored_at: f64,
    applied_dark: Option<bool>,
    pub(super) icon_applied: bool,
    pub(super) tray_key: Option<(usize, usize, Lang, crate::model::MinimizeToTrayMode)>,
    system: Option<System>,
    cpu_usage: f32,
    used_memory_mb: u64,
    last_sys_refresh: f64,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let config = store::load_config();
        let servers = store::load_servers();
        let lang = Lang::resolve(config.language);
        let palette = theme::palette_for(config.theme);
        theme::install_fonts(&cc.egui_ctx);
        theme::apply(&cc.egui_ctx, config.theme);

        let mut system = System::new().ok();
        if let Some(sys) = system.as_mut() {
            sys.refresh_memory();
            sys.refresh_cpu_usage();
        }
        let used_memory_mb = system
            .as_ref()
            .map(|s| s.used_memory() / (1024 * 1024))
            .unwrap_or(0);
        let cpu_usage = system.as_ref().map(|s| s.global_cpu_usage()).unwrap_or(0.0);
        let create_form = CreateForm::new(&config, &servers);
        let settings_ui = SettingsUi::new(&config);
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .worker_threads(2)
            .build()
            .expect("failed to start async runtime");
        let (bg_tx, bg_rx) = tokio::sync::mpsc::unbounded_channel();
        let http = crate::api::build_client();

        crate::tray::start(cc.egui_ctx.clone());
        crate::tray::set_enabled(config.minimize_to_tray_mode != crate::model::MinimizeToTrayMode::None);

        Self {
            config,
            servers,
            lang,
            palette,
            screen: Screen::Servers,
            search: String::new(),
            sort_idx: 0,
            filter_idx: 0,
            create_form,
            detail_tab: 0,
            console_input: String::new(),
            properties: PropertiesState::default(),
            mods_ui: ModsUi::default(),
            server_settings_ui: ServerSettingsUi::default(),
            settings_ui,
            processes: ProcessManager::new(),
            exiting: false,
            pending_delete: None,
            pending_mod_delete: None,
            renaming: None,
            runtime,
            bg_tx,
            bg_rx,
            http,
            toasts: Vec::new(),
            update_available: None,
            update_checking: false,
            update_check_manual: false,
            update_applying: None,
            update_checked_once: false,
            last_check_attempt: None,
            in_tray: false,
            restored_at: 0.0,
            applied_dark: Some(palette.is_dark),
            icon_applied: false,
            tray_key: None,
            system,
            cpu_usage,
            used_memory_mb,
            last_sys_refresh: 0.0,
        }
    }

    pub fn push_toast(&mut self, ctx: &egui::Context, kind: ToastKind, text: impl Into<String>) {
        let now = ctx.input(|i| i.time);
        self.toasts.push(Toast {
            kind,
            text: text.into(),
            created: now,
        });
    }

    pub fn tr(&self, key: &str) -> &'static str {
        t(self.lang, key)
    }

    fn apply_theme_if_needed(&mut self, ctx: &egui::Context) {
        let desired = self.config.theme;
        let palette = theme::palette_for(desired);
        let is_dark = palette.is_dark;
        // Compare resolved darkness so System theme follows Windows changes at runtime.
        if self.applied_dark != Some(is_dark) {
            theme::apply(ctx, desired);
            self.palette = palette;
            self.applied_dark = Some(is_dark);
        }
    }

    fn refresh_system(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        if now - self.last_sys_refresh >= 1.0 {
            self.last_sys_refresh = now;
            if let Some(sys) = self.system.as_mut() {
                sys.refresh_cpu_usage();
                sys.refresh_memory();
                self.cpu_usage = sys.global_cpu_usage();
                self.used_memory_mb = sys.used_memory() / (1024 * 1024);
            }
            ctx.request_repaint_after(Duration::from_secs(1));
        }
    }

    pub(super) fn set_theme(&mut self, ctx: &egui::Context, mode: ThemeMode) {
        self.config.theme = mode;
        self.applied_dark = None;
        self.apply_theme_if_needed(ctx);
    }

    pub(super) fn save_config(&mut self) {
        if let Err(e) = store::save_config(&self.config) {
            crate::log::error("store", format!("failed to save konserva.json: {e}"));
        }
    }

    pub(super) fn save_servers(&mut self) {
        if let Err(e) = store::save_servers(&self.servers) {
            crate::log::error("store", format!("failed to save servers.json: {e}"));
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.apply_theme_if_needed(&ctx);
        if !self.icon_applied && crate::single::apply_window_icon() {
            self.icon_applied = true;
        }
        self.handle_window_events(&ctx);
        self.refresh_system(&ctx);
        self.poll_background(&ctx);
        self.maybe_check_updates(&ctx);

        let pal = self.palette;
        // Built-in panel separators would stack on top of our 1px hairlines.
        Panel::top("konserva_title")
            .exact_size(theme::TITLE_BAR_HEIGHT)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::new().fill(pal.title_bar).inner_margin(Margin::ZERO))
            .show(ui, |ui| self.title_bar(ui));

        Panel::bottom("konserva_status")
            .exact_size(theme::STATUS_BAR_HEIGHT)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::new().fill(pal.title_bar).inner_margin(Margin::ZERO))
            .show(ui, |ui| self.status_bar(ui));

        egui::CentralPanel::default()
            .frame(Frame::new().fill(pal.bg).inner_margin(Margin::ZERO))
            .show(ui, |ui| self.content(ui));

        self.toasts(&ctx);
        self.pending_delete_modal(&ctx);
        self.pending_mod_delete_modal(&ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.exiting = true;
        self.processes.shutdown_all();
    }
}
