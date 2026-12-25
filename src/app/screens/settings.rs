use egui::{
    CornerRadius, Id, Rect, RichText, ScrollArea, Sense, Ui,
    Vec2,
};

use super::super::{App, ToastKind};
use super::Note;
use crate::events::BgMsg;
use crate::i18n::{t, t_fmt, Lang};
use crate::icons::{self, Icon};
use crate::java;
use crate::model::{
    AppConfig, DownloadSource, JavaInstallation, Language, MinimizeToTrayMode, ThemeMode, APP_VERSION,
};
use crate::paths::Paths;
use crate::theme;
use crate::components::{self, section, setting_row, tokens, BadgeTone, ButtonVariant};

const UPDATE_INTERVALS: [u32; 8] = [1, 2, 6, 12, 24, 48, 72, 168];

pub struct SettingsUi {
    pub ram_min: String,
    pub ram_max: String,
    pub ram_error: Option<bool>,
    pub java_scanning: bool,
    pub java_adding: bool,
    pub pending_java_delete: Option<String>,
    pub update_status: Option<Note>,
    pub saved_at: Option<f64>,
}

impl SettingsUi {
    pub fn new(config: &AppConfig) -> Self {
        Self {
            ram_min: config.default_ram_min.to_string(),
            ram_max: config.default_ram_max.to_string(),
            ram_error: None,
            java_scanning: false,
            java_adding: false,
            pending_java_delete: None,
            update_status: None,
            saved_at: None,
        }
    }
}

fn interval_label(lang: Lang, hours: u32) -> String {
    if hours >= 24 && hours % 24 == 0 {
        t_fmt(lang, "settings_days", &[&(hours / 24).to_string()])
    } else {
        t_fmt(lang, "settings_hours", &[&hours.to_string()])
    }
}

impl App {
    fn note_saved(&mut self, ctx: &egui::Context) {
        self.settings_ui.saved_at = Some(ctx.input(|i| i.time));
    }

    pub(super) fn settings_screen(&mut self, ui: &mut Ui) {
        let pal = self.palette;
        let lang = self.lang;
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        self.settings_ui.update_status = self
            .settings_ui
            .update_status
            .take()
            .filter(|n| now - n.created < 8.0);

        // Java delete confirmation
        if let Some(id) = self.settings_ui.pending_java_delete.clone() {
            let label = self
                .config
                .java_installations
                .iter()
                .find(|j| j.id == id)
                .map(|j| format!("{} {} ({})", j.name, j.major_version, j.path))
                .unwrap_or_default();
            let message = t_fmt(lang, "settings_java_delete_message", &[&label]);
            match components::confirm_dialog(
                &ctx,
                &pal,
                t(lang, "settings_java_delete_title"),
                &message,
                t(lang, "delete"),
                t(lang, "cancel"),
                true,
            ) {
                Some(true) => {
                    self.settings_ui.pending_java_delete = None;
                    if java::remove_java(&mut self.config, &id) {
                        self.save_config();
                    } else {
                        self.push_toast(&ctx, ToastKind::Error, t(lang, "settings_java_delete_failed"));
                    }
                }
                Some(false) => self.settings_ui.pending_java_delete = None,
                None => {}
            }
        }

        ScrollArea::vertical()
            .id_salt("settings_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(tokens::PAGE_PADDING_TOP);
                components::page(ui, |ui| {
                        // ================= General =================
                        section(ui, &pal, t(lang, "settings_global"), |ui| {
                            setting_row(
                                ui,
                                &pal,
                                t(lang, "settings_servers_dir"),
                                t(lang, "settings_servers_dir_desc"),
                                |ui| {
                                    if components::button(
                                        ui,
                                        &pal,
                                        t(lang, "settings_open"),
                                        Some(Icon::Folder),
                                        ButtonVariant::Secondary,
                                    )
                                    .clicked()
                                    {
                                        let dir = Paths::get().servers_dir();
                                        if crate::server_ops::open_folder(&dir.to_string_lossy()).is_err()
                                        {
                                            self.push_toast(&ctx, ToastKind::Error, t(lang, "err_open_folder"));
                                        }
                                    }
                                },
                            );
                            ui.horizontal(|ui| {
                                ui.add_space(tokens::CARD_PADDING_X);
                                ui.label(
                                    RichText::new(Paths::get().servers_dir().to_string_lossy())
                                        .font(tokens::caption())
                                        .color(pal.text_tertiary),
                                );
                            });
                            ui.add_space(tokens::ROW_PADDING_Y);

                            setting_row(
                                ui,
                                &pal,
                                t(lang, "settings_ram"),
                                t(lang, "settings_ram_desc"),
                                |ui| {
                                    let mut changed = false;
                                    let r1 = components::text_input(
                                        ui,
                                        &pal,
                                        Id::unique("settings_ram_max"),
                                        &mut self.settings_ui.ram_max,
                                        "4096",
                                        86.0,
                                    );
                                    ui.label(
                                        RichText::new(t(lang, "settings_ram_max"))
                                            .font(theme::font_id(12.0))
                                            .color(pal.text_tertiary),
                                    );
                                    let r2 = components::text_input(
                                        ui,
                                        &pal,
                                        Id::unique("settings_ram_min"),
                                        &mut self.settings_ui.ram_min,
                                        "1024",
                                        86.0,
                                    );
                                    ui.label(
                                        RichText::new(t(lang, "settings_ram_min"))
                                            .font(theme::font_id(12.0))
                                            .color(pal.text_tertiary),
                                    );
                                    if r1.changed() || r2.changed() {
                                        changed = true;
                                    }
                                    if changed {
                                        let min = self.settings_ui.ram_min.trim().parse::<u32>();
                                        let max = self.settings_ui.ram_max.trim().parse::<u32>();
                                        match (min, max) {
                                            (Ok(min), Ok(max))
                                                if crate::model::validate_ram(min, max).is_ok() =>
                                            {
                                                self.config.default_ram_min = min;
                                                self.config.default_ram_max = max;
                                                self.settings_ui.ram_error = None;
                                                self.save_config();
                                                self.settings_ui.saved_at = Some(ctx.input(|i| i.time));
                                            }
                                            (Ok(_), Ok(_)) => {
                                                self.settings_ui.ram_error = Some(true);
                                            }
                                            _ => {
                                                // Still typing a number.
                                                self.settings_ui.ram_error = None;
                                            }
                                        }
                                    }
                                    if self.settings_ui.ram_error.is_some() {
                                        ui.label(
                                            RichText::new(t(lang, "err_ram_range"))
                                                .font(theme::font_id(12.0))
                                                .color(pal.danger),
                                        );
                                    }
                                },
                            );

                            setting_row(
                                ui,
                                &pal,
                                t(lang, "settings_tray"),
                                t(lang, "settings_tray_desc"),
                                |ui| {
                                    let modes = [
                                        MinimizeToTrayMode::None,
                                        MinimizeToTrayMode::OnClose,
                                        MinimizeToTrayMode::OnMinimize,
                                        MinimizeToTrayMode::Always,
                                    ];
                                    let labels: Vec<String> = [
                                        "tray_none",
                                        "tray_on_close",
                                        "tray_on_minimize",
                                        "tray_always",
                                    ]
                                    .iter()
                                    .map(|k| t(lang, k).to_string())
                                    .collect();
                                    let idx = components::select_index(&modes, &self.config.minimize_to_tray_mode);
                                    if let Some(i) = components::dropdown(
                                        ui,
                                        &pal,
                                        Id::unique("settings_tray_mode"),
                                        &labels[idx],
                                        160.0,
                                        &labels,
                                    ) {
                                        self.config.minimize_to_tray_mode = modes[i];
                                        crate::tray::set_enabled(modes[i] != MinimizeToTrayMode::None);
                                        self.save_config();
                                        self.note_saved(&ctx);
                                    }
                                },
                            );
                        });

                        // ================= Java =================
                        section(ui, &pal, t(lang, "settings_java"), |ui| {
                            if self.config.java_installations.is_empty() {
                                components::card_row(ui, &pal, |ui| {
                                    ui.label(
                                        RichText::new(t(lang, "settings_java_empty"))
                                            .font(tokens::body())
                                            .color(pal.text_tertiary),
                                    );
                                });
                            } else {
                                let installations = self.config.java_installations.clone();
                                for java in &installations {
                                    components::card_row(ui, &pal, |ui| {
                                        ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.set_width((ui.available_width() - 130.0).max(120.0));
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    RichText::new(&java.name)
                                                        .font(tokens::body_strong())
                                                        .color(pal.text),
                                                );
                                                if java.is_default {
                                                    components::badge(
                                                        ui,
                                                        &pal,
                                                        t(lang, "ssettings_java_default"),
                                                        BadgeTone::Accent,
                                                    );
                                                }
                                            });
                                            ui.label(
                                                RichText::new(format!(
                                                    "Java {} · {}",
                                                    java.major_version, java.version
                                                ))
                                                .font(tokens::caption())
                                                .color(pal.text_secondary),
                                            );
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&java.path)
                                                        .font(tokens::caption())
                                                        .color(pal.text_tertiary),
                                                )
                                                .truncate(),
                                            );
                                        });
                                        components::align_items::trailing(ui, tokens::SPACE_2, |ui| {
                                            ui.add_space(tokens::CARD_PADDING_X);
                                            if components::icon_button(ui, &pal, Icon::Trash, true)
                                                .on_hover_text(t(lang, "delete"))
                                                .clicked()
                                            {
                                                self.settings_ui.pending_java_delete =
                                                    Some(java.id.clone());
                                            }
                                            if !java.is_default
                                                && components::button(
                                                    ui,
                                                    &pal,
                                                    t(lang, "settings_java_set_default"),
                                                    None,
                                                    ButtonVariant::Secondary,
                                                )
                                                .clicked()
                                            {
                                                if java::set_default_java(&mut self.config, &java.id) {
                                                    self.save_config();
                                                    self.note_saved(&ctx);
                                                }
                                            }
                                        });
                                    });
                                    });
                            }
                            }
                            components::card_row(ui, &pal, |ui| {
                                ui.horizontal(|ui| {
                                ui.add_enabled_ui(!self.settings_ui.java_scanning, |ui| {
                                    if components::button(
                                        ui,
                                        &pal,
                                        if self.settings_ui.java_scanning {
                                            t(lang, "settings_java_scanning")
                                        } else {
                                            t(lang, "settings_java_scan")
                                        },
                                        Some(Icon::Refresh),
                                        ButtonVariant::Secondary,
                                    )
                                    .clicked()
                                    {
                                        self.start_java_scan(&ctx);
                                    }
                                });
                                ui.add_enabled_ui(!self.settings_ui.java_adding, |ui| {
                                    if components::button(
                                        ui,
                                        &pal,
                                        t(lang, "settings_java_add"),
                                        Some(Icon::Plus),
                                        ButtonVariant::Secondary,
                                    )
                                    .clicked()
                                    {
                                        let picked = rfd::FileDialog::new()
                                            .set_title(t(lang, "settings_select_java"))
                                            .add_filter("Java", &["exe"])
                                            .pick_file();
                                        if let Some(path) = picked {
                                            self.start_java_add(&ctx, path);
                                        }
                                    }
                                });
                                if self.settings_ui.java_scanning || self.settings_ui.java_adding {
                                    components::spinner(ui, &pal, 14.0);
                                }
                                });
                            });
                        });

                        // ================= Appearance =================
                        section(ui, &pal, t(lang, "settings_appearance"), |ui| {
                            setting_row(
                                ui,
                                &pal,
                                t(lang, "settings_theme"),
                                t(lang, "settings_theme_desc"),
                                |ui| {
                                    let modes = [ThemeMode::System, ThemeMode::Dark, ThemeMode::Light];
                                    let labels: Vec<String> = ["theme_system", "theme_dark", "theme_light"]
                                        .iter()
                                        .map(|k| t(lang, k).to_string())
                                        .collect();
                                    let idx = components::select_index(&modes, &self.config.theme);
                                    let items: Vec<components::Segment> = labels
                                        .iter()
                                        .map(|l| components::Segment::text(l.as_str()))
                                        .collect();
                                    if let Some(i) = components::segmented(
                                        ui,
                                        &pal,
                                        Id::unique("settings_theme"),
                                        idx,
                                        &items,
                                        0.0,
                                    ) {
                                        self.set_theme(&ctx, modes[i]);
                                        self.save_config();
                                        self.note_saved(&ctx);
                                    }
                                },
                            );
                            setting_row(
                                ui,
                                &pal,
                                t(lang, "settings_language"),
                                t(lang, "settings_language_desc"),
                                |ui| {
                                    let langs = [Language::System, Language::English, Language::Russian];
                                    let labels = [
                                        t(lang, "settings_language_system").to_string(),
                                        t(lang, "settings_language_english").to_string(),
                                        t(lang, "settings_language_russian").to_string(),
                                    ];
                                    let idx = components::select_index(&langs, &self.config.language);
                                    let items: Vec<components::Segment> = labels
                                        .iter()
                                        .map(|l| components::Segment::text(l.as_str()))
                                        .collect();
                                    if let Some(i) = components::segmented(
                                        ui,
                                        &pal,
                                        Id::unique("settings_language"),
                                        idx,
                                        &items,
                                        0.0,
                                    ) {
                                        self.config.language = langs[i];
                                        self.lang = Lang::resolve(langs[i]);
                                        self.save_config();
                                    }
                                },
                            );
                        });

                        // ================= Console =================
                        section(ui, &pal, t(lang, "settings_console"), |ui| {
                            setting_row(
                                ui,
                                &pal,
                                t(lang, "settings_console_autoscroll"),
                                t(lang, "settings_console_autoscroll_desc"),
                                |ui| {
                                    if components::toggle(ui, &pal, &mut self.config.console_auto_scroll)
                                        .changed()
                                    {
                                        self.save_config();
                                        self.note_saved(&ctx);
                                    }
                                },
                            );
                            setting_row(
                                ui,
                                &pal,
                                t(lang, "settings_console_wordwrap"),
                                t(lang, "settings_console_wordwrap_desc"),
                                |ui| {
                                    if components::toggle(ui, &pal, &mut self.config.console_word_wrap)
                                        .changed()
                                    {
                                        self.save_config();
                                        self.note_saved(&ctx);
                                    }
                                },
                            );
                        });

                        // ================= Downloads =================
                        section(ui, &pal, t(lang, "settings_download"), |ui| {
                            setting_row(
                                ui,
                                &pal,
                                t(lang, "settings_download_source"),
                                t(lang, "settings_download_source_desc"),
                                |ui| {
                                    let sources = [DownloadSource::VanillaApi, DownloadSource::Bmclapi];
                                    let labels: Vec<String> = ["source_vanilla", "source_bmcl"]
                                        .iter()
                                        .map(|k| t(lang, k).to_string())
                                        .collect();
                                    let idx = components::select_index(&sources, &self.config.download_source);
                                    let items: Vec<components::Segment> = labels
                                        .iter()
                                        .map(|l| components::Segment::text(l.as_str()))
                                        .collect();
                                    if let Some(i) = components::segmented(
                                        ui,
                                        &pal,
                                        Id::unique("settings_download_source"),
                                        idx,
                                        &items,
                                        0.0,
                                    ) {
                                        self.config.download_source = sources[i];
                                        self.save_config();
                                        self.note_saved(&ctx);
                                    }
                                },
                            );
                        });

                        // ================= Updates =================
                        section(ui, &pal, t(lang, "settings_updates"), |ui| {
                            setting_row(
                                ui,
                                &pal,
                                t(lang, "settings_check_updates"),
                                t(lang, "settings_check_updates_desc"),
                                |ui| {
                                    if components::toggle(ui, &pal, &mut self.config.check_updates)
                                        .changed()
                                    {
                                        self.save_config();
                                        self.note_saved(&ctx);
                                    }
                                },
                            );
                            setting_row(
                                ui,
                                &pal,
                                t(lang, "settings_check_mode"),
                                "",
                                |ui| {
                                    let labels = [
                                        t(lang, "settings_on_launch").to_string(),
                                        t(lang, "settings_scheduled").to_string(),
                                    ];
                                    let idx = if self.config.check_updates { 1 } else { 0 };
                                    let items: Vec<components::Segment> = labels
                                        .iter()
                                        .map(|l| components::Segment::text(l.as_str()))
                                        .collect();
                                    if let Some(i) = components::segmented(
                                        ui,
                                        &pal,
                                        Id::unique("settings_check_mode"),
                                        idx,
                                        &items,
                                        0.0,
                                    ) {
                                        let scheduled = i == 1;
                                        if self.config.check_updates != scheduled {
                                            self.config.check_updates = scheduled;
                                            self.save_config();
                                            self.note_saved(&ctx);
                                        }
                                    }
                                },
                            );
                            if self.config.check_updates {
                                setting_row(
                                    ui,
                                    &pal,
                                    t(lang, "settings_check_interval"),
                                    t(lang, "settings_check_interval_desc"),
                                    |ui| {
                                        let current = self.config.update_check_interval_hours;
                                        let labels: Vec<String> = UPDATE_INTERVALS
                                            .iter()
                                            .map(|h| interval_label(lang, *h))
                                            .collect();
                                        let idx = UPDATE_INTERVALS
                                            .iter()
                                            .position(|h| *h == current)
                                            .unwrap_or(4);
                                        if let Some(i) = components::dropdown(
                                            ui,
                                            &pal,
                                            Id::unique("settings_check_interval"),
                                            &labels[idx],
                                            160.0,
                                            &labels,
                                        ) {
                                            self.config.update_check_interval_hours = UPDATE_INTERVALS[i];
                                            self.save_config();
                                            self.note_saved(&ctx);
                                        }
                                    },
                                );
                            }
                            components::card_row(ui, &pal, |ui| {
                                ui.horizontal(|ui| {
                                ui.add_enabled_ui(
                                    !self.update_checking && self.update_applying.is_none(),
                                    |ui| {
                                        if components::button(
                                            ui,
                                            &pal,
                                            t(lang, "settings_check_now"),
                                            Some(Icon::Refresh),
                                            ButtonVariant::Secondary,
                                        )
                                        .clicked()
                                        {
                                            self.start_update_check(&ctx, true);
                                        }
                                    },
                                );
                                if self.update_checking {
                                    components::spinner(ui, &pal, 14.0);
                                    ui.add_space(2.0);
                                    ui.label(
                                        RichText::new(t(lang, "status_checking"))
                                            .font(theme::font_id(12.0))
                                            .color(pal.text_secondary),
                                    );
                                } else if let Some((percent, message)) = &self.update_applying {
                                    components::spinner(ui, &pal, 14.0);
                                    components::progress_bar(ui, &pal, percent / 100.0, 120.0);
                                    ui.label(
                                        RichText::new(message)
                                            .font(tokens::caption())
                                            .color(pal.text_secondary),
                                    );
                                } else if let Some(upd) = &self.update_available {
                                    ui.label(
                                        RichText::new(t_fmt(
                                            lang,
                                            "settings_update_available",
                                            &[&upd.version],
                                        ))
                                        .font(tokens::caption())
                                        .color(pal.accent),
                                    );
                                    if components::button(
                                        ui,
                                        &pal,
                                        t(lang, "status_update"),
                                        Some(Icon::Download),
                                        ButtonVariant::Primary,
                                    )
                                    .clicked()
                                    {
                                        self.start_update_apply(&ctx);
                                    }
                                } else if let Some(note) = &self.settings_ui.update_status {
                                    ui.label(
                                        RichText::new(note.text(lang))
                                            .font(tokens::caption())
                                            .color(if note.good { pal.success } else { pal.danger }),
                                    );
                                }
                                });
                            });
                        });

                        // ================= About =================
                        section(ui, &pal, t(lang, "settings_about"), |ui| {
                            components::card_row(ui, &pal, |ui| {
                                components::align_items::row(ui, tokens::SPACE_3, |ui| {
                                    let (rect, _) =
                                        ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                                    ui.painter().rect_filled(
                                        rect,
                                        CornerRadius::same(tokens::RADIUS_LG),
                                        pal.accent,
                                    );
                                    icons::draw(
                                        ui.painter(),
                                        Rect::from_center_size(rect.center(), Vec2::splat(24.0)),
                                        Icon::Cube,
                                        pal.on_accent,
                                        1.8,
                                    );
                                    components::align_items::column(ui, 2.0, |ui| {
                                        components::align_items::row(ui, tokens::SPACE_2, |ui| {
                                            ui.label(
                                                RichText::new("Konserva")
                                                    .font(theme::bold(17.0))
                                                    .color(pal.text),
                                            );
                                            ui.label(
                                                RichText::new(format!("v{APP_VERSION}"))
                                                    .font(tokens::caption())
                                                    .color(pal.text_tertiary),
                                            );
                                        });
                                        ui.label(
                                            RichText::new(t(lang, "settings_about_desc"))
                                                .font(tokens::caption())
                                                .color(pal.text_secondary),
                                        );
                                    });
                                });
                            });
                            components::card_row(ui, &pal, |ui| {
                                ui.label(
                                    RichText::new(t(lang, "settings_supported_loaders"))
                                        .font(tokens::caption_medium())
                                        .color(pal.text_secondary),
                                );
                                ui.add_space(2.0);
                                ui.label(
                                    RichText::new(
                                        "Vanilla · Forge · NeoForge · Fabric · Quilt · Paper",
                                    )
                                    .font(tokens::caption())
                                    .color(pal.text_tertiary),
                                );
                            });
                        });

                        ui.add_space(tokens::SPACE_3);
                });
            });
    }

    fn start_java_scan(&mut self, ctx: &egui::Context) {
        if self.settings_ui.java_scanning {
            return;
        }
        self.settings_ui.java_scanning = true;
        let tx = self.bg_tx.clone();
        let ctx = ctx.clone();
        self.runtime.spawn(async move {
            let res = tokio::task::spawn_blocking(java::scan_installed_java)
                .await
                .map_err(|e| format!("scan failed: {e}"));
            let _ = tx.send(BgMsg::JavaScanDone(res));
            ctx.request_repaint();
        });
    }

    fn start_java_add(&mut self, ctx: &egui::Context, path: std::path::PathBuf) {
        if self.settings_ui.java_adding {
            return;
        }
        self.settings_ui.java_adding = true;
        let tx = self.bg_tx.clone();
        let ctx = ctx.clone();
        self.runtime.spawn(async move {
            let res = tokio::task::spawn_blocking(move || {
                java::inspect_java(&path, None).ok_or_else(|| "err_java_invalid".to_string())
            })
            .await
            .unwrap_or_else(|e| Err(format!("check failed: {e}")));
            let _ = tx.send(BgMsg::JavaAdded(res));
            ctx.request_repaint();
        });
    }

    pub(crate) fn on_java_scan_done(
        &mut self,
        ctx: &egui::Context,
        result: Result<Vec<JavaInstallation>, String>,
    ) {
        self.settings_ui.java_scanning = false;
        let lang = self.lang;
        match result {
            Ok(found) => {
                // Drop entries whose files disappeared.
                self.config
                    .java_installations
                    .retain(|j| std::path::Path::new(&j.path).is_file());
                let mut added = 0usize;
                for candidate in found {
                    if self
                        .config
                        .java_installations
                        .iter()
                        .any(|j| j.path.eq_ignore_ascii_case(&candidate.path))
                    {
                        continue;
                    }
                    let mut fresh = candidate;
                    if self.config.java_installations.iter().any(|j| j.id == fresh.id) {
                        fresh.id = format!("{:08x}", chrono::Local::now().timestamp_subsec_nanos());
                    }
                    self.config.java_installations.push(fresh);
                    added += 1;
                }
                // Keep the default selection valid.
                let valid = self
                    .config
                    .default_java_id
                    .as_ref()
                    .map(|id| self.config.java_installations.iter().any(|j| &j.id == id))
                    .unwrap_or(false);
                if !valid {
                    self.config.default_java_id =
                        self.config.java_installations.first().map(|j| j.id.clone());
                }
                for j in &mut self.config.java_installations {
                    j.is_default = Some(&j.id) == self.config.default_java_id.as_ref();
                }
                self.save_config();
                let total = self.config.java_installations.len();
                if total == 0 {
                    self.push_toast(ctx, ToastKind::Info, t(lang, "settings_java_scan_none"));
                } else {
                    let _ = added;
                    self.push_toast(
                        ctx,
                        ToastKind::Success,
                        t_fmt(lang, "settings_java_scan_success", &[&total.to_string()]),
                    );
                }
            }
            Err(e) => {
                crate::log::warn("java", format!("scan failed: {e}"));
                self.push_toast(ctx, ToastKind::Error, t(lang, "settings_java_scan_error"));
            }
        }
    }

    pub(crate) fn on_java_added(
        &mut self,
        ctx: &egui::Context,
        result: Result<JavaInstallation, String>,
    ) {
        self.settings_ui.java_adding = false;
        let lang = self.lang;
        match result {
            Ok(mut java) => {
                if let Some(existing) = self
                    .config
                    .java_installations
                    .iter()
                    .find(|j| j.path.eq_ignore_ascii_case(&java.path))
                {
                    let id = existing.id.clone();
                    java.id = id;
                } else {
                    if self.config.java_installations.is_empty() {
                        java.is_default = true;
                        self.config.default_java_id = Some(java.id.clone());
                    }
                    self.config.java_installations.push(java);
                }
                self.save_config();
                self.push_toast(ctx, ToastKind::Success, t(lang, "settings_java_added"));
            }
            Err(_) => {
                self.push_toast(ctx, ToastKind::Error, t(lang, "settings_java_invalid"));
            }
        }
    }
}
