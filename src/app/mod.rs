mod background;
mod screens;
mod status_bar;
mod title_bar;
mod updates;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use gpui::{
    Animation, AnimationExt as _, AnyElement, AppContext as _, Context, Edges, Entity, IntoElement,
    Render, ScrollHandle, Subscription, Window, div, prelude::*, px,
};
use gpui_base::input::{InputState, TextareaState};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

use crate::i18n::{Lang, t};
use crate::model::{AppConfig, Server, ThemeMode};
use crate::notify::Notify;
use crate::process::ProcessManager;
use crate::store;
use crate::theme::{self, Palette};
use crate::update::AvailableUpdate;

use screens::{
    CreateForm, ModsUi, PendingModDelete, PendingModUpdate, PropertiesState, ServerSettingsUi,
    SettingsUi,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpnpCmd {
    Add { port: u16, name: String },
    Delete { port: u16 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Screen {
    Servers,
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

/// Launch or startup failure shown as a modal listing every detected problem.
#[derive(Debug, Clone)]
pub struct LaunchError {
    pub title: String,
    pub message: String,
    pub issues: Vec<crate::process::LaunchIssue>,
}

pub struct ServerContextMenu {
    pub server_id: String,
    pub x: f32,
    pub y: f32,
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
    /// Windows 11 Mica backdrop is active (translucent surfaces).
    pub mica: bool,
    /// Create-server dialog shown over the server list.
    pub show_create: bool,
    /// Active tab on the server detail page (0 console, 1 addons, 2 settings, 3 properties).
    pub detail_tab: usize,
    pub console_input: String,
    pub properties: PropertiesState,
    pub mods_ui: ModsUi,
    pub server_settings_ui: ServerSettingsUi,
    pub settings_ui: SettingsUi,
    pub processes: ProcessManager,
    /// Set when the window closes so auto-restart does not fight shutdown.
    pub exiting: bool,
    /// Update confirmation dialog is open.
    pub update_confirm: bool,
    /// Server launch failure dialog with all detected startup problems.
    pub launch_error: Option<LaunchError>,
    /// Server id awaiting delete confirmation.
    pub pending_delete: Option<String>,
    /// Server list context menu anchored at the right-click position.
    pub server_context_menu: Option<ServerContextMenu>,
    /// Mod awaiting delete confirmation.
    pub pending_mod_delete: Option<PendingModDelete>,
    /// Mod update awaiting confirmation before stopping a running server.
    pub pending_mod_update: Option<PendingModUpdate>,
    /// (server id, edited name) while renaming on the detail page.
    pub renaming: Option<(String, String)>,
    pub(super) runtime: tokio::runtime::Runtime,
    pub(super) bg_tx: tokio::sync::mpsc::UnboundedSender<crate::events::BgMsg>,
    pub(super) upnp_tx: Sender<UpnpCmd>,
    pub(super) notify: Notify,
    pub(super) http: reqwest::Client,
    pub(super) toasts: Vec<Toast>,
    pub update_available: Option<AvailableUpdate>,
    pub update_checking: bool,
    pub(super) update_check_manual: bool,
    /// Progress and status line while an update is being downloaded/applied.
    pub update_applying: Option<(f32, String)>,
    pub(super) update_checked_once: bool,
    pub(super) in_tray: bool,
    pub(super) restored_at: f64,
    applied_dark: Option<bool>,
    applied_accent: Option<(u8, u8, u8)>,
    applied_dwm_dark: Option<bool>,
    pub(super) icon_applied: bool,
    pub(super) tray_key: Option<(usize, usize, Lang, crate::model::MinimizeToTrayMode)>,
    system: Option<System>,
    servers_cpu_usage: f32,
    servers_memory_mb: u64,
    last_sys_refresh: f64,
    started: Instant,
    /// Ask the next frame to close the window.
    pub(super) want_close: bool,
    /// Background wait for managed servers to stop is running.
    shutdown_in_progress: bool,
    /// gpui-base text editors keyed by field name.
    pub inputs: HashMap<String, Entity<InputState>>,
    pub textareas: HashMap<String, Entity<TextareaState>>,
    pub input_values: HashMap<String, String>,
    input_subs: Vec<Subscription>,
    pending_input_sync: Vec<(String, String)>,
    /// Currently open dropdown/popover id.
    pub open_popup: Option<&'static str>,
    /// Field key waiting for its Enter key to be handled with a window.
    pending_enter: Option<String>,
    /// Console output scroll state and last seen buffer revision for auto-scroll.
    pub console_scroll: ScrollHandle,
    pub console_scroll_rev: u64,
    console_rev: u64,
    /// Field keys whose text editors were created during the current frame.
    just_created: HashSet<String>,
}

impl App {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let config = store::load_config();
        let servers = store::load_servers();
        let lang = Lang::resolve(config.language);
        let mut palette = theme::palette_for(config.theme, false);
        let mica = theme::enable_mica(window, palette.is_dark);
        if mica {
            palette = theme::palette_for(config.theme, true);
        }
        theme::sync_base_theme(cx, &palette);

        let system = System::new().ok();
        let create_form = CreateForm::new(&config, &servers);
        let settings_ui = SettingsUi::new(&config);
        let runtime = match tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .worker_threads(2)
            .build()
        {
            Ok(runtime) => runtime,
            Err(e) => {
                crate::log::error("main", format!("failed to start async runtime: {e}"));
                crate::single::show_fatal_error(&format!(
                    "Konserva could not start its background runtime.\n\n{e}"
                ));
            }
        };
        let (bg_tx, mut bg_rx) = tokio::sync::mpsc::unbounded_channel::<crate::events::BgMsg>();
        let http = match crate::api::build_client() {
            Ok(http) => http,
            Err(e) => {
                crate::log::error("main", &e);
                crate::single::show_fatal_error(&format!(
                    "Konserva could not initialize networking.\n\n{e}"
                ));
            }
        };

        let (upnp_tx, upnp_rx) = std::sync::mpsc::channel::<UpnpCmd>();
        background::spawn_upnp_worker(upnp_rx, bg_tx.clone());

        let wake = Arc::new(tokio::sync::Notify::new());
        let notify: Notify = {
            let wake = wake.clone();
            Arc::new(move || wake.notify_one())
        };
        crate::single::register_main_hwnd(window);
        crate::tray::start(notify.clone());

        // Background message pump: wakes on every message, on tray nudges and
        // on a 250 ms timer for status refresh, tray polling and toast expiry.
        let executor = cx.background_executor().clone();
        let app_weak = cx.entity().downgrade();
        let close_weak = cx.entity().downgrade();
        let wake_rx = wake;
        cx.spawn_in(window, async move |_this, cx| {
            loop {
                let timer = executor.timer(Duration::from_millis(250));
                tokio::select! {
                    msg = bg_rx.recv() => {
                        match msg {
                            Some(msg) => {
                                let _ = app_weak.update(cx, |app, cx| app.on_bg(msg, cx));
                            }
                            None => break,
                        }
                    }
                    _ = wake_rx.notified() => {
                        let _ = app_weak.update(cx, |app, cx| app.tick(cx));
                    }
                    _ = timer => {
                        let _ = app_weak.update(cx, |app, cx| app.tick(cx));
                    }
                }
            }
        })
        .detach();

        // Minimizing an OnMinimize/Always window hides it from the taskbar into the tray.
        let vis_weak = cx.entity().downgrade();
        window
            .observe_window_visibility(move |visibility, window, cx| {
                if visibility != gpui::WindowVisibility::Hidden {
                    return;
                }
                let _ = vis_weak.update(cx, |app, cx| {
                    let mode = app.config.minimize_to_tray_mode;
                    if !app.exiting
                        && matches!(
                            mode,
                            crate::model::MinimizeToTrayMode::OnMinimize
                                | crate::model::MinimizeToTrayMode::Always
                        )
                    {
                        app.in_tray = true;
                        app.restored_at = app.now();
                        crate::single::hide_window(window);
                        cx.notify();
                    }
                });
            })
            .detach();

        // Close-to-tray hides the window; otherwise stop servers in the background first.
        window.on_window_should_close(cx, move |window, cx| {
            let mut allow = true;
            let _ = close_weak.update(cx, |app, cx| {
                if app.should_hide_on_close() {
                    app.in_tray = true;
                    app.restored_at = app.now();
                    crate::single::hide_window(window);
                } else {
                    app.close_now(cx);
                }
                allow = false;
            });
            allow
        });

        let mut app = Self {
            config,
            servers,
            lang,
            palette,
            screen: Screen::Servers,
            search: String::new(),
            sort_idx: 0,
            filter_idx: 0,
            create_form,
            mica,
            show_create: false,
            detail_tab: 0,
            console_input: String::new(),
            properties: PropertiesState::default(),
            mods_ui: ModsUi::default(),
            server_settings_ui: ServerSettingsUi::default(),
            settings_ui,
            processes: ProcessManager::new(),
            exiting: false,
            update_confirm: false,
            launch_error: None,
            pending_delete: None,
            server_context_menu: None,
            pending_mod_delete: None,
            pending_mod_update: None,
            renaming: None,
            runtime,
            bg_tx,
            upnp_tx,
            notify,
            http,
            toasts: Vec::new(),
            update_available: None,
            update_checking: false,
            update_check_manual: false,
            update_applying: None,
            update_checked_once: false,
            in_tray: false,
            restored_at: 0.0,
            applied_dark: Some(palette.is_dark),
            applied_accent: theme::system_accent_rgb(),
            applied_dwm_dark: Some(palette.is_dark),
            icon_applied: false,
            tray_key: None,
            system,
            servers_cpu_usage: 0.0,
            servers_memory_mb: 0,
            last_sys_refresh: 0.0,
            started: Instant::now(),
            want_close: false,
            shutdown_in_progress: false,
            inputs: HashMap::new(),
            textareas: HashMap::new(),
            input_values: HashMap::new(),
            input_subs: Vec::new(),
            pending_input_sync: Vec::new(),
            open_popup: None,
            pending_enter: None,
            console_scroll: ScrollHandle::new(),
            console_scroll_rev: 0,
            console_rev: 0,
            just_created: HashSet::new(),
        };
        app.start_initial_java_scan();
        app
    }

    pub fn now(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    pub fn tr(&self, key: &str) -> &'static str {
        t(self.lang, key)
    }

    fn should_hide_on_close(&self) -> bool {
        !self.exiting
            && matches!(
                self.config.minimize_to_tray_mode,
                crate::model::MinimizeToTrayMode::OnClose
                    | crate::model::MinimizeToTrayMode::Always
            )
    }

    pub fn push_toast(&mut self, cx: &mut Context<Self>, kind: ToastKind, text: impl Into<String>) {
        let now = self.now();
        self.toasts.push(Toast {
            kind,
            text: text.into(),
            created: now,
        });
        cx.notify();
    }

    pub(super) fn apply_theme_if_needed(&mut self, cx: &mut Context<Self>) {
        let desired = self.config.theme;
        let accent = theme::system_accent_rgb();
        let palette = theme::palette_for(desired, self.mica);
        let is_dark = palette.is_dark;
        // Compare resolved darkness and the system accent so System theme and
        // the Windows accent color follow changes at runtime.
        if self.applied_dark != Some(is_dark) || self.applied_accent != accent {
            theme::sync_base_theme(cx, &palette);
            self.palette = palette;
            self.applied_dark = Some(is_dark);
            self.applied_accent = accent;
            self.applied_dwm_dark = None;
            cx.notify();
        }
    }

    pub(super) fn set_theme(&mut self, cx: &mut Context<Self>, mode: ThemeMode) {
        self.config.theme = mode;
        self.applied_dark = None;
        self.apply_theme_if_needed(cx);
    }

    pub(super) fn save_config(&mut self) -> bool {
        if let Err(e) = store::save_config(&self.config) {
            crate::log::error("store", format!("failed to save konserva.json: {e}"));
            return false;
        }
        true
    }

    pub(super) fn save_servers(&mut self) -> bool {
        if let Err(e) = store::save_servers(&self.servers) {
            crate::log::error("store", format!("failed to save servers.json: {e}"));
            return false;
        }
        true
    }

    pub(super) fn save_config_with_toast(&mut self, cx: &mut Context<Self>) -> bool {
        if self.save_config() {
            true
        } else {
            self.push_toast(cx, ToastKind::Error, t(self.lang, "err_save_config"));
            false
        }
    }

    pub(super) fn save_servers_with_toast(&mut self, cx: &mut Context<Self>) -> bool {
        if self.save_servers() {
            true
        } else {
            self.push_toast(cx, ToastKind::Error, t(self.lang, "err_save_servers"));
            false
        }
    }

    /// Stops every managed server and quits once the background wait completes.
    pub fn close_now(&mut self, cx: &mut Context<Self>) {
        if self.exiting && (self.shutdown_in_progress || self.processes.active_pids().is_empty()) {
            return;
        }
        self.exiting = true;
        let token = self.processes.begin_shutdown();
        if token.is_empty() {
            self.processes.finish_shutdown();
            cx.quit();
            return;
        }
        self.shutdown_in_progress = true;
        let tx = self.bg_tx.clone();
        std::thread::spawn(move || {
            token.wait();
            let _ = tx.send(crate::events::BgMsg::ShutdownDone);
        });
        cx.notify();
    }

    pub(super) fn finish_exit(&mut self, cx: &mut Context<Self>) {
        self.shutdown_in_progress = false;
        self.processes.finish_shutdown();
        cx.quit();
    }

    /// Requests a close from a click handler (respects close-to-tray).
    pub fn request_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.should_hide_on_close() {
            self.in_tray = true;
            self.restored_at = self.now();
            crate::single::hide_window(window);
        } else {
            self.close_now(cx);
        }
    }

    /// Refreshes CPU/RAM of the running server processes once per second.
    fn refresh_system(&mut self) -> bool {
        let now = self.now();
        if now - self.last_sys_refresh < 1.0 {
            return false;
        }
        self.last_sys_refresh = now;
        let pids: Vec<Pid> = self
            .processes
            .active_pids()
            .into_iter()
            .map(Pid::from_u32)
            .collect();
        let (cpu, mem) = match self.system.as_mut() {
            Some(sys) => {
                let mut cpu = 0.0f32;
                let mut mem = 0u64;
                if !pids.is_empty() {
                    sys.refresh_processes_specifics(
                        ProcessesToUpdate::Some(&pids),
                        true,
                        ProcessRefreshKind::nothing().with_cpu().with_memory(),
                    );
                    let cores = sys.cpus().len().max(1) as f32;
                    for pid in &pids {
                        if let Some(process) = sys.process(*pid) {
                            cpu += process.cpu_usage();
                            mem += process.memory();
                        }
                    }
                    // sysinfo reports process CPU as a share of one core.
                    cpu = (cpu / cores).clamp(0.0, 100.0);
                }
                (cpu, mem / (1024 * 1024))
            }
            None => return false,
        };
        let changed = (cpu - self.servers_cpu_usage).abs() >= 0.1 || mem != self.servers_memory_mb;
        self.servers_cpu_usage = cpu;
        self.servers_memory_mb = mem;
        changed
    }

    /// Periodically drains tray events, system stats, timers and update checks.
    pub(super) fn tick(&mut self, cx: &mut Context<Self>) {
        self.apply_theme_if_needed(cx);
        if !self.icon_applied && crate::single::apply_window_icon() {
            self.icon_applied = true;
        }
        self.handle_window_events(cx);
        if self.refresh_system() {
            cx.notify();
        }
        self.processes.tick(self.lang);
        // Keep the status pulse smooth while a server is starting or stopping.
        let pulsing = self.servers.iter().any(|s| {
            matches!(
                self.processes.status(&s.id),
                crate::model::ServerStatus::Starting | crate::model::ServerStatus::Stopping
            )
        });
        if pulsing {
            cx.notify();
        }
        let rev = self.processes.console_revision();
        if rev != self.console_rev {
            self.console_rev = rev;
            cx.notify();
        }
        let now = self.now();
        let before = self.toasts.len();
        self.toasts.retain(|t| now - t.created < 4.5);
        if self.toasts.len() != before {
            cx.notify();
        }
        if self.prune_saved_marks(now) {
            cx.notify();
        }
        self.maybe_check_updates(cx);
        if self.want_close {
            self.want_close = false;
            self.close_now(cx);
        }
    }

    /// Handles tray commands and keeps tray labels in sync.
    fn handle_window_events(&mut self, cx: &mut Context<Self>) {
        for ev in crate::tray::take_events() {
            match ev {
                crate::tray::TrayEvent::Open => {
                    self.in_tray = false;
                    self.restored_at = self.now();
                    crate::single::focus_window();
                    cx.notify();
                }
                crate::tray::TrayEvent::Exit => {
                    self.want_close = true;
                    cx.notify();
                }
            }
        }
        let mode = self.config.minimize_to_tray_mode;
        let total = self.servers.len();
        let running = self.processes.running_count();
        crate::tray::set_enabled(self.in_tray);
        let key = (total, running, self.lang, mode);
        if self.tray_key != Some(key) {
            self.tray_key = Some(key);
            let lang = self.lang;
            let status = crate::i18n::t_fmt(
                lang,
                "tray_status",
                &[&total.to_string(), &running.to_string()],
            );
            let tooltip = if running > 0 {
                format!(
                    "Konserva — {}/{} {}",
                    running,
                    total,
                    crate::i18n::t(lang, "status_running_short")
                )
            } else {
                crate::i18n::t(lang, "tray_tooltip").to_string()
            };
            crate::tray::set_texts(
                crate::i18n::t(lang, "tray_open"),
                &status,
                crate::i18n::t(lang, "tray_exit"),
                &tooltip,
            );
        }
    }

    /// Returns the text editor for `key`, creating and subscribing it on first use.
    pub fn input(
        &mut self,
        key: &str,
        initial: &str,
        placeholder: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        if let Some(entity) = self.inputs.get(key) {
            if entity.read(cx).presentation().placeholder().as_ref() != placeholder {
                entity.update(cx, |state, cx| {
                    state.set_placeholder(placeholder.to_string(), window, cx);
                });
            }
            return entity.clone();
        }
        let state = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(placeholder.to_string())
                .default_value(initial.to_string())
        });
        let key_owned = key.to_string();
        let sub = cx.subscribe(
            &state,
            move |this, state, ev: &gpui_base::input::InputEvent, cx| match ev {
                gpui_base::input::InputEvent::Change => {
                    let value = state.read(cx).value().to_string();
                    this.on_input_change(&key_owned, value, cx);
                }
                gpui_base::input::InputEvent::PressEnter { .. } => {
                    this.pending_enter = Some(key_owned.clone());
                    cx.notify();
                }
                _ => {}
            },
        );
        self.input_subs.push(sub);
        self.inputs.insert(key.to_string(), state.clone());
        self.input_values
            .entry(key.to_string())
            .or_insert_with(|| initial.to_string());
        self.just_created.insert(key.to_string());
        state
    }

    /// Returns the multiline text editor for `key`.
    pub fn textarea(
        &mut self,
        key: &str,
        initial: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<TextareaState> {
        if let Some(entity) = self.textareas.get(key) {
            return entity.clone();
        }
        let state = cx.new(|cx| {
            let mut state = TextareaState::new(window, cx)
                .rows(4)
                .default_value(initial.to_string());
            state.set_editor_paddings(Edges {
                top: px(0.0),
                right: px(crate::components::tokens::CONTROL_PADDING_X),
                bottom: px(0.0),
                left: px(0.0),
            });
            state
        });
        let key_owned = key.to_string();
        let sub = cx.subscribe(
            &state,
            move |this, state, ev: &gpui_base::input::InputEvent, cx| {
                if matches!(ev, gpui_base::input::InputEvent::Change) {
                    let value = state.read(cx).value().to_string();
                    this.on_input_change(&key_owned, value, cx);
                }
            },
        );
        self.input_subs.push(sub);
        self.textareas.insert(key.to_string(), state.clone());
        self.input_values
            .entry(key.to_string())
            .or_insert_with(|| initial.to_string());
        state
    }

    /// Queues a programmatic value change; applied at the start of the next frame.
    pub fn queue_input(&mut self, key: &str, value: impl Into<String>) {
        self.pending_input_sync
            .push((key.to_string(), value.into()));
    }

    fn flush_input_sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for (key, value) in std::mem::take(&mut self.pending_input_sync) {
            self.input_values.insert(key.clone(), value.clone());
            if let Some(state) = self.inputs.get(&key) {
                state.update(cx, |state, cx| state.set_value(value.clone(), window, cx));
            }
            if let Some(state) = self.textareas.get(&key) {
                state.update(cx, |state, cx| state.set_value(value.clone(), window, cx));
            }
        }
    }

    /// Value of a text field, falling back to its initial value.
    pub fn value(&self, key: &str) -> String {
        self.input_values.get(key).cloned().unwrap_or_default()
    }

    fn on_input_change(&mut self, key: &str, value: String, cx: &mut Context<Self>) {
        self.input_values.insert(key.to_string(), value.clone());
        match key {
            "servers_search" => self.search = value.clone(),
            "console_command" => self.console_input = value.clone(),
            "rename_input" => {
                if let Some((_, buf)) = self.renaming.as_mut() {
                    *buf = value.clone();
                }
            }
            _ => {}
        }
        self.on_screen_input_change(key, value, cx);
        cx.notify();
    }

    fn on_input_enter(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.on_screen_input_enter(key, window, cx);
    }

    fn on_bg(&mut self, msg: crate::events::BgMsg, cx: &mut Context<Self>) {
        self.poll_background(msg, cx);
        cx.notify();
    }

    fn content(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        match self.screen.clone() {
            Screen::Servers => self.servers_screen(window, cx).into_any_element(),
            Screen::ServerDetail(id) => self
                .server_detail_screen(window, cx, &id)
                .into_any_element(),
            Screen::Settings => self.settings_screen(window, cx).into_any_element(),
        }
    }

    /// Bottom-center toast stack.
    fn toasts_layer(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.toasts.is_empty() {
            return None;
        }
        let pal = self.palette;
        let now = self.now();
        let weak = cx.entity().downgrade();
        let mut items: Vec<AnyElement> = self
            .toasts
            .iter()
            .enumerate()
            .rev()
            .map(|(idx, toast)| {
                let (icon, color) = match toast.kind {
                    ToastKind::Success => (crate::icons::Icon::Check, pal.success),
                    ToastKind::Error => (crate::icons::Icon::Close, pal.danger),
                    ToastKind::Warning => (crate::icons::Icon::Warning, pal.warning),
                    ToastKind::Info => (crate::icons::Icon::Info, pal.accent),
                };
                let age = now - toast.created;
                let appear = ((age / 0.15).clamp(0.0, 1.0)) as f32;
                let vanish = (((4.5 - age) / 0.25).clamp(0.0, 1.0)) as f32;
                let weak_dismiss = weak.clone();
                div()
                    .id(crate::components::eid_n("toast", idx))
                    .flex()
                    .items_center()
                    .gap(px(crate::components::tokens::SPACE_2))
                    .px(px(crate::components::tokens::SPACE_3))
                    .py(px(crate::components::tokens::SPACE_2))
                    .rounded(px(theme::RADIUS_LG))
                    .bg(pal.popup_bg)
                    .border_1()
                    .border_color(pal.border)
                    .shadow_lg()
                    .occlude()
                    .cursor(gpui::CursorStyle::PointingHand)
                    .opacity(appear.min(vanish))
                    .on_click(move |_, _, cx| {
                        let _ = weak_dismiss.update(cx, |app, cx| {
                            if idx < app.toasts.len() {
                                app.toasts.remove(idx);
                            }
                            cx.notify();
                        });
                    })
                    .child(crate::icons::icon(icon, 16.0, color, 1.8).into_any_element())
                    .child(
                        div()
                            .line_height(px(crate::components::tokens::LINE_BODY))
                            .text_size(px(crate::components::tokens::BODY_SIZE))
                            .text_color(pal.text)
                            .child(toast.text.clone()),
                    )
                    .into_any_element()
            })
            .collect();
        items.reverse();
        Some(
            div()
                .absolute()
                .left(px(0.0))
                .right(px(0.0))
                .bottom(px(40.0))
                .flex()
                .justify_center()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(crate::components::tokens::SPACE_2))
                        .children(items),
                )
                .into_any_element(),
        )
    }
}

impl Render for App {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.flush_input_sync(window, cx);
        self.apply_theme_if_needed(cx);
        if self.mica && self.applied_dwm_dark != Some(self.palette.is_dark) {
            theme::set_dwm_dark(window, self.palette.is_dark);
            self.applied_dwm_dark = Some(self.palette.is_dark);
        }
        if let Some(key) = self.pending_enter.take() {
            self.on_input_enter(&key, window, cx);
        }
        if self.want_close {
            self.want_close = false;
            self.close_now(cx);
        }
        let pal = self.palette;
        let screen_key = match &self.screen {
            Screen::Servers => "servers".to_string(),
            Screen::ServerDetail(id) => format!("detail:{id}"),
            Screen::Settings => "settings".to_string(),
        };
        let screens = self.content(window, cx);
        let screens = div().size_full().child(screens).with_animation(
            crate::components::eid(format!("screen:{screen_key}")),
            Animation::new(theme::MOTION_NORMAL).with_easing(theme::ease_out),
            |el, delta| el.opacity(delta),
        );
        div()
            .size_full()
            .relative()
            .bg(pal.bg)
            .font_family(theme::FONT_UI)
            .text_size(px(crate::components::tokens::BODY_SIZE))
            .text_color(pal.text)
            .flex()
            .flex_col()
            .child(self.title_bar(window, cx))
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.0))
                    .flex()
                    .flex_col()
                    .child(screens),
            )
            .child(self.status_bar(cx))
            .children(self.create_modal_layer(window, cx))
            .children(self.toasts_layer(cx))
            .children(self.server_context_menu_layer(window, cx))
            .children(self.modals_layer(window, cx))
    }
}
