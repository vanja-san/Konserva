use gpui::{
    AnyElement, Context, FontWeight, Hsla, IntoElement, SharedString, Window, div, prelude::*, px,
};

use super::super::{App, ToastKind};
use super::Note;
use crate::components::button::{ButtonSize, ButtonVariant, button};
use crate::components::eid_n;
use crate::components::tokens;
use crate::components::{
    BadgeTone, Segment, action_row, badge, card_row, dropdown, dropdown_width, input_field,
    progress_bar, scroll_area, section, section_with_status, segmented, setting_row, spinner,
    toggle, tooltip,
};
use crate::events::BgMsg;
use crate::i18n::{Lang, t, t_fmt};
use crate::icons::{self, Icon};
use crate::java;
use crate::model::{
    APP_VERSION, AppConfig, DownloadSource, JavaInstallation, Language, MinimizeToTrayMode,
    ThemeMode,
};
use crate::paths::Paths;
use crate::theme;

const UPDATE_INTERVALS: [u32; 8] = [1, 2, 6, 12, 24, 48, 72, 168];
const SAVED_NOTICE_SECS: f64 = 2.5;

#[derive(Default)]
struct SavedMarks {
    at: std::collections::HashMap<&'static str, f64>,
}

impl SavedMarks {
    fn mark(&mut self, section: &'static str, now: f64) {
        self.at.insert(section, now);
    }

    fn clear(&mut self, section: &str) {
        self.at.remove(section);
    }

    fn prune(&mut self, now: f64) -> bool {
        let before = self.at.len();
        self.at.retain(|_, saved| now - *saved < SAVED_NOTICE_SECS);
        self.at.len() != before
    }

    fn status(
        &self,
        section: &str,
        lang: Lang,
        pal: &theme::Palette,
        now: f64,
    ) -> Option<(SharedString, Hsla)> {
        let saved = *self.at.get(section)?;
        if now - saved >= SAVED_NOTICE_SECS {
            return None;
        }
        Some((t(lang, "message_changes_saved").into(), pal.success))
    }
}

pub struct SettingsUi {
    pub ram_min: String,
    pub ram_max: String,
    pub ram_error: Option<bool>,
    pub java_scanning: bool,
    pub java_scan_quiet: bool,
    pub java_adding: bool,
    pub pending_java_delete: Option<String>,
    pub update_status: Option<Note>,
    saved: SavedMarks,
}

impl SettingsUi {
    pub fn new(config: &AppConfig) -> Self {
        Self {
            ram_min: config.default_ram_min.to_string(),
            ram_max: config.default_ram_max.to_string(),
            ram_error: None,
            java_scanning: false,
            java_scan_quiet: false,
            java_adding: false,
            pending_java_delete: None,
            update_status: None,
            saved: SavedMarks::default(),
        }
    }
}

fn interval_label(lang: Lang, hours: u32) -> String {
    if hours >= 24 && hours.is_multiple_of(24) {
        t_fmt(lang, "settings_days", &[&(hours / 24).to_string()])
    } else {
        t_fmt(lang, "settings_hours", &[&hours.to_string()])
    }
}

fn index_of<T: PartialEq>(items: &[T], value: &T) -> usize {
    items.iter().position(|x| x == value).unwrap_or(0)
}

/// Small muted label used inside setting controls.
fn small(pal: &theme::Palette, text: impl Into<gpui::SharedString>) -> impl IntoElement {
    div()
        .text_size(px(tokens::CAPTION_SIZE))
        .text_color(pal.text_tertiary)
        .child(text.into())
}

impl App {
    pub(crate) fn note_saved(&mut self, section: &'static str) {
        let now = self.now();
        self.settings_ui.saved.mark(section, now);
    }

    fn save_and_note(&mut self, cx: &mut Context<Self>, section: &'static str) {
        if self.save_config_with_toast(cx) {
            self.note_saved(section);
        }
    }

    pub(crate) fn prune_saved_marks(&mut self, now: f64) -> bool {
        self.settings_ui.saved.prune(now)
    }

    pub(crate) fn settings_screen(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let pal = self.palette;
        let lang = self.lang;
        let now = self.now();
        self.settings_ui.update_status = self
            .settings_ui
            .update_status
            .take()
            .filter(|n| now - n.created < 8.0);
        let weak = cx.entity().downgrade();

        // ================= General =================
        let weak_open_dir = weak.clone();
        let ram_max_state = self.input(
            "settings_ram_max",
            &self.settings_ui.ram_max.clone(),
            "4096",
            window,
            cx,
        );
        let ram_min_state = self.input(
            "settings_ram_min",
            &self.settings_ui.ram_min.clone(),
            "1024",
            window,
            cx,
        );
        let modes = [
            MinimizeToTrayMode::None,
            MinimizeToTrayMode::OnClose,
            MinimizeToTrayMode::OnMinimize,
            MinimizeToTrayMode::Always,
        ];
        let tray_labels: Vec<String> = [
            "tray_none",
            "tray_on_close",
            "tray_on_minimize",
            "tray_always",
        ]
        .iter()
        .map(|k| t(lang, k).to_string())
        .collect();
        let tray_idx = index_of(&modes, &self.config.minimize_to_tray_mode);
        let weak_tray_open = weak.clone();
        let weak_tray_pick = weak.clone();

        let mut general_rows: Vec<AnyElement> = Vec::new();
        let dir_row = setting_row(
            &pal,
            t(lang, "settings_servers_dir"),
            t(lang, "settings_servers_dir_desc"),
            button(
                "settings_open_dir",
                t(lang, "settings_open"),
                Some(Icon::Folder),
                ButtonVariant::Secondary,
                ButtonSize::Md,
                &pal,
                true,
            )
            .on_click(move |_, _, cx| {
                let _ = weak_open_dir.update(cx, |app, cx| {
                    let dir = Paths::get().servers_dir();
                    if crate::server_ops::open_folder(&dir.to_string_lossy()).is_err() {
                        let msg = t(app.lang, "err_open_folder");
                        app.push_toast(cx, ToastKind::Error, msg);
                    }
                });
            }),
            false,
        );
        general_rows.push(
            div()
                .w_full()
                .flex()
                .flex_col()
                .child(dir_row)
                .child(
                    div()
                        .w_full()
                        .px(px(tokens::CARD_PADDING_X))
                        .pb(px(tokens::ROW_PADDING_Y))
                        .text_size(px(tokens::CAPTION_SIZE))
                        .text_color(pal.text_tertiary)
                        .child(Paths::get().servers_dir().to_string_lossy().to_string()),
                )
                .into_any_element(),
        );

        let ram_control = div()
            .flex()
            .items_center()
            .gap(px(tokens::SPACE_2))
            .child(small(&pal, t(lang, "settings_ram_max")))
            .child(input_field(&ram_max_state, &pal, window, cx).w(px(78.0)))
            .child(small(&pal, t(lang, "settings_ram_min")))
            .child(input_field(&ram_min_state, &pal, window, cx).w(px(78.0)));
        let mut ram_col = div()
            .flex()
            .flex_col()
            .items_end()
            .gap(px(2.0))
            .child(ram_control);
        if self.settings_ui.ram_error.is_some() {
            ram_col = ram_col.child(
                div()
                    .text_size(px(12.0))
                    .text_color(pal.danger)
                    .child(t(lang, "err_ram_range")),
            );
        }
        general_rows.push(
            setting_row(
                &pal,
                t(lang, "settings_ram"),
                t(lang, "settings_ram_desc"),
                ram_col,
                true,
            )
            .into_any_element(),
        );
        general_rows.push(
            setting_row(
                &pal,
                t(lang, "settings_tray"),
                t(lang, "settings_tray_desc"),
                dropdown(
                    "settings_tray_mode",
                    tray_labels[tray_idx].clone(),
                    tray_idx,
                    160.0,
                    tray_labels,
                    self.open_popup == Some("settings_tray_mode"),
                    &pal,
                    true,
                    move |open, _, cx| {
                        let _ = weak_tray_open.update(cx, |app, cx| {
                            if open {
                                app.open_popup = Some("settings_tray_mode");
                            } else if app.open_popup == Some("settings_tray_mode") {
                                app.open_popup = None;
                            }
                            cx.notify();
                        });
                    },
                    move |idx, _, cx| {
                        let mode = modes.get(idx).copied().unwrap_or(MinimizeToTrayMode::None);
                        let _ = weak_tray_pick.update(cx, |app, cx| {
                            app.config.minimize_to_tray_mode = mode;
                            crate::tray::set_enabled(mode != MinimizeToTrayMode::None);
                            app.save_and_note(cx, "general");
                            app.open_popup = None;
                            cx.notify();
                        });
                    },
                ),
                true,
            )
            .into_any_element(),
        );

        // ================= Java =================
        let mut java_rows: Vec<AnyElement> = Vec::new();
        if self.config.java_installations.is_empty() {
            java_rows.push(
                card_row(
                    &pal,
                    div()
                        .text_size(px(tokens::BODY_SIZE))
                        .text_color(pal.text_tertiary)
                        .child(t(lang, "settings_java_empty")),
                    false,
                )
                .into_any_element(),
            );
        } else {
            let installations = self.config.java_installations.clone();
            for (i, java) in installations.iter().enumerate() {
                let weak_del = weak.clone();
                let java_id = java.id.clone();
                let weak_default = weak.clone();
                let java_id_default = java.id.clone();
                let mut title_row = div().flex().items_center().gap(px(8.0)).child(
                    div()
                        .text_size(px(tokens::BODY_SIZE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(pal.text)
                        .child(format!("Java {} · {}", java.major_version, java.version)),
                );
                if java.is_default {
                    title_row = title_row.child(badge(
                        t(lang, "ssettings_java_default"),
                        BadgeTone::Accent,
                        &pal,
                    ));
                }
                let mut actions = div().flex().items_center().gap(px(tokens::SPACE_2)).child(
                    button(
                        eid_n("java_trash", i),
                        "",
                        Some(Icon::Trash),
                        ButtonVariant::IconDanger,
                        ButtonSize::Md,
                        &pal,
                        true,
                    )
                    .tooltip(tooltip(t(lang, "delete"), &pal))
                    .on_click(move |_, _, cx| {
                        let _ = weak_del.update(cx, |app, cx| {
                            app.settings_ui.pending_java_delete = Some(java_id.clone());
                            cx.notify();
                        });
                    }),
                );
                if !java.is_default {
                    actions = actions.child(
                        button(
                            eid_n("java_default", i),
                            t(lang, "settings_java_set_default"),
                            None,
                            ButtonVariant::Secondary,
                            ButtonSize::Md,
                            &pal,
                            true,
                        )
                        .on_click(move |_, _, cx| {
                            let _ = weak_default.update(cx, |app, cx| {
                                if java::set_default_java(&mut app.config, &java_id_default) {
                                    app.save_and_note(cx, "java");
                                    cx.notify();
                                }
                            });
                        }),
                    );
                }
                java_rows.push(
                    card_row(
                        &pal,
                        div()
                            .flex()
                            .items_center()
                            .gap(px(tokens::SPACE_3))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .flex()
                                    .flex_col()
                                    .gap(px(tokens::TITLE_DESC_GAP))
                                    .child(title_row)
                                    .child(
                                        div()
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_size(px(tokens::CAPTION_SIZE))
                                            .text_color(pal.text_tertiary)
                                            .child(java.path.clone()),
                                    ),
                            )
                            .child(actions),
                        i > 0,
                    )
                    .into_any_element(),
                );
            }
        }
        {
            let weak_scan = weak.clone();
            let weak_add = weak.clone();
            let scanning = self.settings_ui.java_scanning;
            let adding = self.settings_ui.java_adding;
            let scan_label = if scanning {
                t(lang, "settings_java_scanning")
            } else {
                t(lang, "settings_java_scan")
            };
            let row = div()
                .flex()
                .items_center()
                .gap(px(tokens::SPACE_2))
                .child(
                    button(
                        "java_scan",
                        scan_label,
                        Some(Icon::Refresh),
                        ButtonVariant::Secondary,
                        ButtonSize::Md,
                        &pal,
                        !scanning,
                    )
                    .on_click(move |_, _, cx| {
                        let _ = weak_scan.update(cx, |app, cx| app.start_java_scan(cx));
                    }),
                )
                .child(
                    button(
                        "java_add",
                        t(lang, "settings_java_add"),
                        Some(Icon::Plus),
                        ButtonVariant::Secondary,
                        ButtonSize::Md,
                        &pal,
                        !adding,
                    )
                    .on_click(move |_, window, cx| {
                        let tx = weak_add.update(cx, |app, _| app.bg_tx.clone()).ok();
                        if let Some(tx) = tx {
                            crate::pickers::pick_file_async(
                                crate::pickers::hwnd(window) as usize,
                                t(lang, "settings_select_java").to_string(),
                                "Java".to_string(),
                                "exe".to_string(),
                                move |path| {
                                    let _ = tx.send(BgMsg::JavaFilePicked(path));
                                },
                            );
                        }
                    }),
                )
                .when(scanning || adding, |r| {
                    r.child(spinner("settings_java_busy", 14.0, &pal))
                });
            java_rows.push(
                action_row(
                    &pal,
                    div().flex().items_center().child(row),
                    !java_rows.is_empty(),
                )
                .into_any_element(),
            );
        }

        // ================= Appearance =================
        let theme_rows = vec![
            {
                let theme_modes = [ThemeMode::System, ThemeMode::Dark, ThemeMode::Light];
                let labels: Vec<String> = ["theme_system", "theme_dark", "theme_light"]
                    .iter()
                    .map(|k| t(lang, k).to_string())
                    .collect();
                let idx = index_of(&theme_modes, &self.config.theme);
                let width = dropdown_width(&labels);
                let weak_theme_open = weak.clone();
                let weak_theme_pick = weak.clone();
                setting_row(
                    &pal,
                    t(lang, "settings_theme"),
                    t(lang, "settings_theme_desc"),
                    dropdown(
                        "settings_theme",
                        labels[idx].clone(),
                        idx,
                        width,
                        labels,
                        self.open_popup == Some("settings_theme"),
                        &pal,
                        true,
                        move |open, _, cx| {
                            let _ = weak_theme_open.update(cx, |app, cx| {
                                if open {
                                    app.open_popup = Some("settings_theme");
                                } else if app.open_popup == Some("settings_theme") {
                                    app.open_popup = None;
                                }
                                cx.notify();
                            });
                        },
                        move |i, _, cx| {
                            let mode = theme_modes.get(i).copied().unwrap_or(ThemeMode::System);
                            let _ = weak_theme_pick.update(cx, |app, cx| {
                                app.set_theme(cx, mode);
                                app.save_and_note(cx, "appearance");
                                app.open_popup = None;
                                cx.notify();
                            });
                        },
                    ),
                    false,
                )
                .into_any_element()
            },
            {
                let langs = [Language::System, Language::English, Language::Russian];
                let labels: Vec<String> = [
                    t(lang, "settings_language_system").to_string(),
                    t(lang, "settings_language_english").to_string(),
                    t(lang, "settings_language_russian").to_string(),
                ]
                .to_vec();
                let idx = index_of(&langs, &self.config.language);
                let width = dropdown_width(&labels);
                let weak_lang_open = weak.clone();
                let weak_lang_pick = weak.clone();
                setting_row(
                    &pal,
                    t(lang, "settings_language"),
                    t(lang, "settings_language_desc"),
                    dropdown(
                        "settings_language",
                        labels[idx].clone(),
                        idx,
                        width,
                        labels,
                        self.open_popup == Some("settings_language"),
                        &pal,
                        true,
                        move |open, _, cx| {
                            let _ = weak_lang_open.update(cx, |app, cx| {
                                if open {
                                    app.open_popup = Some("settings_language");
                                } else if app.open_popup == Some("settings_language") {
                                    app.open_popup = None;
                                }
                                cx.notify();
                            });
                        },
                        move |i, _, cx| {
                            let language = langs.get(i).copied().unwrap_or(Language::System);
                            let _ = weak_lang_pick.update(cx, |app, cx| {
                                app.config.language = language;
                                app.lang = Lang::resolve(language);
                                app.save_and_note(cx, "appearance");
                                app.open_popup = None;
                                cx.notify();
                            });
                        },
                    ),
                    true,
                )
                .into_any_element()
            },
        ];

        // ================= Console =================
        let weak_auto = weak.clone();
        let weak_wrap = weak.clone();
        let auto_scroll = self.config.console_auto_scroll;
        let word_wrap = self.config.console_word_wrap;
        let console_rows = vec![
            setting_row(
                &pal,
                t(lang, "settings_console_autoscroll"),
                t(lang, "settings_console_autoscroll_desc"),
                toggle(
                    "settings_auto_scroll",
                    auto_scroll,
                    &pal,
                    move |next, _, _, cx| {
                        let _ = weak_auto.update(cx, |app, cx| {
                            app.config.console_auto_scroll = next;
                            app.save_and_note(cx, "console");
                            cx.notify();
                        });
                    },
                ),
                false,
            )
            .into_any_element(),
            setting_row(
                &pal,
                t(lang, "settings_console_wordwrap"),
                t(lang, "settings_console_wordwrap_desc"),
                toggle(
                    "settings_word_wrap",
                    word_wrap,
                    &pal,
                    move |next, _, _, cx| {
                        let _ = weak_wrap.update(cx, |app, cx| {
                            app.config.console_word_wrap = next;
                            app.save_and_note(cx, "console");
                            cx.notify();
                        });
                    },
                ),
                true,
            )
            .into_any_element(),
        ];

        // ================= Downloads =================
        let weak_download = weak.clone();
        let sources = [DownloadSource::VanillaApi, DownloadSource::Bmclapi];
        let source_labels: Vec<String> = ["source_vanilla", "source_bmcl"]
            .iter()
            .map(|k| t(lang, k).to_string())
            .collect();
        let source_idx = index_of(&sources, &self.config.download_source);
        let source_items: Vec<Segment> = source_labels
            .iter()
            .map(|l| Segment::text(l.clone()))
            .collect();
        let download_rows = vec![
            setting_row(
                &pal,
                t(lang, "settings_download_source"),
                t(lang, "settings_download_source_desc"),
                segmented(
                    "settings_download_source",
                    source_idx,
                    source_items,
                    None,
                    &pal,
                    true,
                    move |i, _, _, cx| {
                        let source = sources
                            .get(i)
                            .copied()
                            .unwrap_or(DownloadSource::VanillaApi);
                        let _ = weak_download.update(cx, |app, cx| {
                            app.config.download_source = source;
                            app.save_and_note(cx, "download");
                            cx.notify();
                        });
                    },
                ),
                false,
            )
            .into_any_element(),
        ];

        // ================= Updates =================
        let weak_check = weak.clone();
        let check_updates = self.config.check_updates;
        let scheduled = check_updates && self.config.update_check_interval_hours > 0;
        let mode_idx = if !check_updates {
            0
        } else if scheduled {
            2
        } else {
            1
        };
        let mode_labels: Vec<String> = vec![
            t(lang, "settings_check_off").to_string(),
            t(lang, "settings_on_launch").to_string(),
            t(lang, "settings_scheduled").to_string(),
        ];
        let mode_width = dropdown_width(&mode_labels);
        let weak_check_open = weak.clone();
        let mut update_rows = vec![
            setting_row(
                &pal,
                t(lang, "settings_check_updates"),
                t(lang, "settings_check_updates_desc"),
                dropdown(
                    "settings_check_mode",
                    mode_labels[mode_idx].clone(),
                    mode_idx,
                    mode_width,
                    mode_labels,
                    self.open_popup == Some("settings_check_mode"),
                    &pal,
                    true,
                    move |open, _, cx| {
                        let _ = weak_check_open.update(cx, |app, cx| {
                            if open {
                                app.open_popup = Some("settings_check_mode");
                            } else if app.open_popup == Some("settings_check_mode") {
                                app.open_popup = None;
                            }
                            cx.notify();
                        });
                    },
                    move |i, _, cx| {
                        let _ = weak_check.update(cx, |app, cx| {
                            match i {
                                0 => app.config.check_updates = false,
                                1 => {
                                    app.config.check_updates = true;
                                    app.config.update_check_interval_hours = 0;
                                }
                                _ => {
                                    app.config.check_updates = true;
                                    if app.config.update_check_interval_hours == 0 {
                                        app.config.update_check_interval_hours = 24;
                                    }
                                }
                            }
                            app.save_and_note(cx, "updates");
                            app.open_popup = None;
                            cx.notify();
                        });
                    },
                ),
                false,
            )
            .into_any_element(),
        ];
        if scheduled {
            let current = self.config.update_check_interval_hours;
            let labels: Vec<String> = UPDATE_INTERVALS
                .iter()
                .map(|h| interval_label(lang, *h))
                .collect();
            let idx = UPDATE_INTERVALS
                .iter()
                .position(|h| *h == current)
                .unwrap_or(4);
            let weak_open = weak.clone();
            let weak_pick = weak.clone();
            update_rows.push(
                setting_row(
                    &pal,
                    t(lang, "settings_check_interval"),
                    t(lang, "settings_check_interval_desc"),
                    dropdown(
                        "settings_check_interval",
                        labels[idx].clone(),
                        idx,
                        160.0,
                        labels,
                        self.open_popup == Some("settings_check_interval"),
                        &pal,
                        true,
                        move |open, _, cx| {
                            let _ = weak_open.update(cx, |app, cx| {
                                if open {
                                    app.open_popup = Some("settings_check_interval");
                                } else if app.open_popup == Some("settings_check_interval") {
                                    app.open_popup = None;
                                }
                                cx.notify();
                            });
                        },
                        move |i, _, cx| {
                            let hours = UPDATE_INTERVALS.get(i).copied().unwrap_or(24);
                            let _ = weak_pick.update(cx, |app, cx| {
                                app.config.update_check_interval_hours = hours;
                                app.save_and_note(cx, "updates");
                                app.open_popup = None;
                                cx.notify();
                            });
                        },
                    ),
                    true,
                )
                .into_any_element(),
            );
        }
        {
            let weak_now = weak.clone();
            let weak_apply = weak.clone();
            let checking = self.update_checking;
            let applying = self.update_applying.clone();
            let available = self.update_available.clone();
            let status = self.settings_ui.update_status.clone();
            let mut row = div().flex().items_center().gap(px(tokens::SPACE_2)).child(
                button(
                    "settings_check_now",
                    t(lang, "settings_check_now"),
                    Some(Icon::Refresh),
                    ButtonVariant::Secondary,
                    ButtonSize::Md,
                    &pal,
                    !checking && applying.is_none(),
                )
                .on_click(move |_, _, cx| {
                    let _ = weak_now.update(cx, |app, cx| app.start_update_check(cx, true));
                }),
            );
            if checking {
                row = row
                    .child(spinner("settings_update_check", 14.0, &pal))
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(pal.text_secondary)
                            .child(t(lang, "status_checking")),
                    );
            } else if let Some((percent, message)) = applying {
                row = row
                    .child(spinner("settings_update_apply", 14.0, &pal))
                    .child(progress_bar(percent / 100.0, 120.0, &pal))
                    .child(
                        div()
                            .text_size(px(tokens::CAPTION_SIZE))
                            .text_color(pal.text_secondary)
                            .child(message),
                    );
            } else if let Some(upd) = available {
                row = row
                    .child(
                        div()
                            .text_size(px(tokens::CAPTION_SIZE))
                            .text_color(pal.accent)
                            .child(t_fmt(lang, "settings_update_available", &[&upd.version])),
                    )
                    .child(
                        button(
                            "settings_update_apply",
                            t(lang, "status_update"),
                            Some(Icon::Download),
                            ButtonVariant::Primary,
                            ButtonSize::Md,
                            &pal,
                            true,
                        )
                        .on_click(move |_, _, cx| {
                            let _ = weak_apply.update(cx, |app, cx| {
                                app.update_confirm = true;
                                cx.notify();
                            });
                        }),
                    );
            } else if let Some(note) = status {
                row = row.child(
                    div()
                        .text_size(px(tokens::CAPTION_SIZE))
                        .text_color(if note.good { pal.success } else { pal.danger })
                        .child(note.text(lang)),
                );
            }
            update_rows.push(card_row(&pal, row, true).into_any_element());
        }

        // ================= About =================
        let about_rows = vec![
            card_row(
                &pal,
                div()
                    .flex()
                    .items_center()
                    .gap(px(tokens::SPACE_3))
                    .child(
                        div()
                            .flex_none()
                            .size(px(40.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(tokens::RADIUS_LG))
                            .bg(pal.accent)
                            .child(
                                icons::icon(Icon::Cube, 21.0, pal.on_accent, 1.9)
                                    .into_any_element(),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .gap(px(tokens::TITLE_DESC_GAP))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(tokens::SPACE_2))
                                    .child(
                                        div()
                                            .text_size(px(tokens::HEADING_SIZE))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(pal.text)
                                            .child("Konserva"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(tokens::CAPTION_SIZE))
                                            .text_color(pal.text_tertiary)
                                            .child(format!("v{APP_VERSION}")),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(tokens::CAPTION_SIZE))
                                    .text_color(pal.text_secondary)
                                    .child(t(lang, "settings_about_desc")),
                            ),
                    ),
                false,
            )
            .into_any_element(),
            card_row(
                &pal,
                div()
                    .flex()
                    .flex_col()
                    .gap(px(tokens::TITLE_DESC_GAP))
                    .child(
                        div()
                            .text_size(px(tokens::CAPTION_SIZE))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(pal.text_secondary)
                            .child(t(lang, "settings_supported_loaders")),
                    )
                    .child(
                        div()
                            .text_size(px(tokens::CAPTION_SIZE))
                            .text_color(pal.text_tertiary)
                            .child("Vanilla · Forge · NeoForge · Fabric · Quilt · Paper"),
                    ),
                true,
            )
            .into_any_element(),
        ];

        let saved = |section: &str| self.settings_ui.saved.status(section, lang, &pal, now);
        let content = div()
            .w_full()
            .px(px(tokens::PAGE_PADDING_X))
            .pt(px(tokens::PAGE_PADDING_TOP))
            .pb(px(tokens::SPACE_3))
            .flex()
            .flex_col()
            .child(section_with_status(
                &pal,
                t(lang, "settings_global"),
                saved("general"),
                general_rows,
            ))
            .child(section_with_status(
                &pal,
                t(lang, "settings_java"),
                saved("java"),
                java_rows,
            ))
            .child(section_with_status(
                &pal,
                t(lang, "settings_appearance"),
                saved("appearance"),
                theme_rows,
            ))
            .child(section_with_status(
                &pal,
                t(lang, "settings_console"),
                saved("console"),
                console_rows,
            ))
            .child(section_with_status(
                &pal,
                t(lang, "settings_download"),
                saved("download"),
                download_rows,
            ))
            .child(section_with_status(
                &pal,
                t(lang, "settings_updates"),
                saved("updates"),
                update_rows,
            ))
            .child(section(&pal, t(lang, "settings_about"), about_rows));

        scroll_area("settings_scroll", &pal, cx.entity(), content).size_full()
    }

    fn spawn_java_scan(&mut self, quiet: bool) {
        if self.settings_ui.java_scanning {
            return;
        }
        self.settings_ui.java_scanning = true;
        self.settings_ui.java_scan_quiet = quiet;
        let tx = self.bg_tx.clone();
        self.runtime.spawn(async move {
            let res = tokio::task::spawn_blocking(java::scan_installed_java)
                .await
                .map_err(|e| format!("scan failed: {e}"));
            let _ = tx.send(BgMsg::JavaScanDone(res));
        });
    }

    pub(crate) fn start_java_scan(&mut self, cx: &mut Context<Self>) {
        self.spawn_java_scan(false);
        cx.notify();
    }

    pub(crate) fn start_initial_java_scan(&mut self) {
        self.spawn_java_scan(true);
    }

    pub(crate) fn start_java_add(&mut self, path: std::path::PathBuf, cx: &mut Context<Self>) {
        if self.settings_ui.java_adding {
            return;
        }
        self.settings_ui.java_adding = true;
        let tx = self.bg_tx.clone();
        self.runtime.spawn(async move {
            let res = tokio::task::spawn_blocking(move || {
                java::inspect_java(&path, None).ok_or_else(|| "err_java_invalid".to_string())
            })
            .await
            .unwrap_or_else(|e| Err(format!("check failed: {e}")));
            let _ = tx.send(BgMsg::JavaAdded(res));
        });
        cx.notify();
    }

    pub(crate) fn on_java_scan_done(
        &mut self,
        cx: &mut Context<Self>,
        result: Result<Vec<JavaInstallation>, String>,
    ) {
        self.settings_ui.java_scanning = false;
        let quiet = self.settings_ui.java_scan_quiet;
        self.settings_ui.java_scan_quiet = false;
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
                    if self
                        .config
                        .java_installations
                        .iter()
                        .any(|j| j.id == fresh.id)
                    {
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
                if self.save_config_with_toast(cx) && !quiet {
                    self.note_saved("java");
                }
                if !quiet {
                    let total = self.config.java_installations.len();
                    if total == 0 {
                        self.push_toast(cx, ToastKind::Info, t(lang, "settings_java_scan_none"));
                    } else {
                        let _ = added;
                        self.push_toast(
                            cx,
                            ToastKind::Success,
                            t_fmt(lang, "settings_java_scan_success", &[&total.to_string()]),
                        );
                    }
                }
            }
            Err(e) => {
                crate::log::warn("java", format!("scan failed: {e}"));
                if !quiet {
                    self.push_toast(cx, ToastKind::Error, t(lang, "settings_java_scan_error"));
                }
            }
        }
    }

    pub(crate) fn on_java_added(
        &mut self,
        cx: &mut Context<Self>,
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
                    let _ = existing;
                    self.push_toast(cx, ToastKind::Error, t(lang, "err_java_already_added"));
                    cx.notify();
                    return;
                }
                if self.config.java_installations.is_empty() {
                    java.is_default = true;
                    self.config.default_java_id = Some(java.id.clone());
                }
                self.config.java_installations.push(java);
                if self.save_config_with_toast(cx) {
                    self.note_saved("java");
                }
                self.push_toast(cx, ToastKind::Success, t(lang, "settings_java_added"));
            }
            Err(err) => {
                let msg = crate::i18n::t_err(lang, &err).unwrap_or_else(|| {
                    crate::log::warn("java", format!("failed to add Java: {err}"));
                    t(lang, "settings_java_invalid").to_string()
                });
                self.push_toast(cx, ToastKind::Error, msg);
            }
        }
    }

    /// Applies RAM field edits as the user types (valid pairs are saved at once).
    pub(crate) fn on_settings_ram_change(&mut self, cx: &mut Context<Self>) {
        let min = self.settings_ui.ram_min.trim().parse::<u32>();
        let max = self.settings_ui.ram_max.trim().parse::<u32>();
        match (min, max) {
            (Ok(min), Ok(max)) if crate::model::validate_ram(min, max).is_ok() => {
                self.config.default_ram_min = min;
                self.config.default_ram_max = max;
                self.settings_ui.ram_error = None;
                self.save_and_note(cx, "general");
            }
            (Ok(_), Ok(_)) => {
                self.settings_ui.ram_error = Some(true);
                self.settings_ui.saved.clear("general");
            }
            _ => {
                self.settings_ui.ram_error = Some(true);
                self.settings_ui.saved.clear("general");
            }
        }
    }
}
