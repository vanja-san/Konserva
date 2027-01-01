use gpui::{AnyElement, Context, FontWeight, IntoElement, Window, div, prelude::*, px};

use super::super::{App, Screen, ToastKind};
use crate::components::button::{ButtonSize, ButtonVariant, button};
use crate::components::tokens;
use crate::components::{
    Segment, TileTone, footer_bar, input_field, scroll_area_with, segmented, tile, tooltip,
};
use crate::i18n::t;
use crate::icons::{self, Icon};
use crate::model::{ModLoaderType, ServerStatus};
use crate::process::LineKind;
use crate::server_ops;
use crate::theme;

fn status_color(status: ServerStatus, pal: &theme::Palette) -> gpui::Hsla {
    match status {
        ServerStatus::Running => pal.success,
        ServerStatus::Starting | ServerStatus::Stopping => pal.accent,
        ServerStatus::Error => pal.danger,
        ServerStatus::Stopped => pal.text_tertiary,
    }
}

fn meta_separator(pal: &theme::Palette) -> gpui::Div {
    div()
        .flex_none()
        .w(px(1.0))
        .h(px(9.0))
        .rounded(px(1.0))
        .bg(pal.divider)
}

fn meta_label(text: impl Into<gpui::SharedString>, pal: &theme::Palette) -> gpui::Div {
    div()
        .flex_none()
        .line_height(px(tokens::LINE_CAPTION))
        .text_size(px(tokens::CAPTION_SIZE))
        .text_color(pal.text_tertiary)
        .whitespace_nowrap()
        .child(text.into())
}

impl App {
    pub(crate) fn server_detail_screen(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        server_id: &str,
    ) -> impl IntoElement {
        let pal = self.palette;
        let lang = self.lang;
        let Some(server) = self.servers.iter().find(|s| s.id == server_id).cloned() else {
            self.screen = Screen::Servers;
            return div();
        };
        let weak = cx.entity().downgrade();
        let status = self.processes.status(&server.id);
        let active = matches!(
            status,
            ServerStatus::Starting | ServerStatus::Running | ServerStatus::Stopping
        );

        // Header: name + metadata on the left, actions on the right.
        let weak_trash = weak.clone();
        let id_trash = server.id.clone();
        let weak_folder = weak.clone();
        let path_folder = server.path.clone();
        let weak_play = weak.clone();
        let id_play = server.id.clone();
        let play_label = if active {
            t(lang, "stop")
        } else {
            t(lang, "play")
        };
        let play_icon = if active { Icon::Stop } else { Icon::Play };
        let status_label = match status {
            ServerStatus::Running => t(lang, "status_running"),
            ServerStatus::Starting => t(lang, "status_starting"),
            ServerStatus::Stopping => t(lang, "status_stopping"),
            ServerStatus::Error => t(lang, "status_error"),
            ServerStatus::Stopped => t(lang, "status_stopped"),
        };

        let header = div()
            .w_full()
            .px(px(tokens::PAGE_PADDING_X))
            .pt(px(tokens::PAGE_PADDING_TOP))
            .pb(px(tokens::SPACE_2))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(tokens::SPACE_3))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .items_center()
                    .gap(px(tokens::LIST_TILE_GAP))
                    .child(tile(TileTone::Neutral, Icon::Cube, 36.0, 19.0, &pal))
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
                                    .gap(px(8.0))
                                    .min_w(px(0.0))
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .child(
                                        div()
                                            .min_w(px(0.0))
                                            .overflow_hidden()
                                            .line_height(px(tokens::LINE_TITLE))
                                            .text_ellipsis()
                                            .text_size(px(tokens::TITLE_SIZE))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(pal.text)
                                            .child(server.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .flex_none()
                                            .line_height(px(tokens::LINE_CAPTION))
                                            .text_size(px(tokens::CAPTION_SIZE))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(status_color(status, &pal))
                                            .child(status_label),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(tokens::SPACE_1_5))
                                    .min_w(px(0.0))
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .child(meta_label(server.mc_version.clone(), &pal))
                                    .child(meta_separator(&pal))
                                    .child(meta_label(server.loader_type().display_name(), &pal))
                                    .child(meta_separator(&pal))
                                    .child(meta_label(
                                        format!("{} {}", t(lang, "port"), server.port),
                                        &pal,
                                    )),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(tokens::ACTION_GAP))
                    .child(
                        button(
                            "detail_trash",
                            "",
                            Some(Icon::Trash),
                            ButtonVariant::IconDanger,
                            ButtonSize::Md,
                            &pal,
                            true,
                        )
                        .tooltip(tooltip(t(lang, "delete"), &pal))
                        .on_click(move |_, _, cx| {
                            let _ = weak_trash.update(cx, |app, cx| {
                                app.pending_delete = Some(id_trash.clone());
                                cx.notify();
                            });
                        }),
                    )
                    .child(
                        button(
                            "detail_folder",
                            "",
                            Some(Icon::Folder),
                            ButtonVariant::Icon,
                            ButtonSize::Md,
                            &pal,
                            true,
                        )
                        .tooltip(tooltip(t(lang, "open_folder"), &pal))
                        .on_click(move |_, _, cx| {
                            let _ = weak_folder.update(cx, |app, cx| {
                                if server_ops::open_folder(&path_folder).is_err() {
                                    let msg = t(app.lang, "err_open_folder");
                                    app.push_toast(cx, ToastKind::Error, msg);
                                }
                            });
                        }),
                    )
                    .child(
                        button(
                            "detail_play",
                            play_label,
                            Some(play_icon),
                            ButtonVariant::Primary,
                            ButtonSize::Md,
                            &pal,
                            true,
                        )
                        .on_click(move |_, _, cx| {
                            let _ = weak_play.update(cx, |app, cx| {
                                app.toggle_server(cx, &id_play);
                            });
                        }),
                    ),
            );

        // Page switcher: console, add-ons, settings, properties.
        let addons_tab = match server.loader_type() {
            ModLoaderType::Paper => Some((t(lang, "tab_plugins"), Icon::Plug)),
            ModLoaderType::Vanilla => None,
            _ => Some((t(lang, "tab_mods"), Icon::Cube)),
        };
        if self.detail_tab == 1 && addons_tab.is_none() {
            self.detail_tab = 0;
        }
        let mut items: Vec<Segment> =
            vec![Segment::with_icon(t(lang, "tab_console"), Icon::Terminal)];
        let mut tab_ids: Vec<usize> = vec![0];
        if let Some((label, icon)) = addons_tab {
            items.push(Segment::with_icon(label, icon));
            tab_ids.push(1);
        }
        items.push(Segment::icon(Icon::ToggleAll, t(lang, "tab_properties")));
        tab_ids.push(3);
        items.push(Segment::icon(Icon::Gear, t(lang, "tab_settings")));
        tab_ids.push(2);
        let selected = tab_ids
            .iter()
            .position(|&id| id == self.detail_tab)
            .unwrap_or(0);
        let weak_tab = weak.clone();
        let tab_ids_click = tab_ids.clone();
        let id_tab = server.id.clone();
        let bar_w =
            (f32::from(window.viewport_size().width) - 2.0 * tokens::PAGE_PADDING_X).max(120.0);
        let tabs = segmented(
            "detail_pages",
            selected,
            items,
            Some(bar_w),
            &pal,
            true,
            move |idx, _, _, cx| {
                let id = tab_ids_click.get(idx).copied().unwrap_or(0);
                let _ = weak_tab.update(cx, |app, cx| {
                    if id == 3 && app.detail_tab != 3 {
                        app.load_properties(&id_tab, Some(super::PropStatus::Loaded));
                    }
                    app.detail_tab = id;
                    app.open_popup = None;
                    cx.notify();
                });
            },
        );

        let body: AnyElement = match self.detail_tab {
            0 => self.console_tab(window, cx, &server.id, active),
            1 => {
                if addons_tab.is_some() {
                    self.mods_tab(window, cx, &server).into_any_element()
                } else {
                    self.console_tab(window, cx, &server.id, active)
                }
            }
            2 => self
                .server_settings_tab(window, cx, &server)
                .into_any_element(),
            3 => self
                .properties_tab(window, cx, &server.id)
                .into_any_element(),
            _ => div().into_any_element(),
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .child(header)
            .child(
                div()
                    .w_full()
                    .px(px(tokens::PAGE_PADDING_X))
                    .pb(px(tokens::SPACE_2))
                    .child(tabs),
            )
            .child(div().flex_1().min_h(px(0.0)).flex().flex_col().child(body))
    }

    fn console_tab(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        server_id: &str,
        active: bool,
    ) -> AnyElement {
        let pal = self.palette;
        let lang = self.lang;
        let weak = cx.entity().downgrade();
        let wrap = self.config.console_word_wrap;
        let auto_scroll = self.config.console_auto_scroll;
        let copy_enabled = self.config.console_copy_button;

        let lines = self.processes.lines(server_id);
        let revision = self.processes.console_version(server_id);

        let output: AnyElement = if lines.is_empty() {
            div()
                .flex_1()
                .min_h(px(0.0))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(tokens::SPACE_2))
                .child(icons::icon(Icon::Terminal, 26.0, pal.status_gray, 1.6).into_any_element())
                .child(
                    div()
                        .text_size(px(tokens::BODY_SIZE))
                        .text_color(pal.text_tertiary)
                        .child(t(lang, "console_empty")),
                )
                .into_any_element()
        } else {
            if auto_scroll && revision != self.console_scroll_rev {
                self.console_scroll.scroll_to_bottom();
            }
            self.console_scroll_rev = revision;
            let rows: Vec<AnyElement> = lines
                .iter()
                .map(|line| {
                    let color = match line.kind {
                        LineKind::Normal => pal.console_text,
                        LineKind::Info => pal.text_secondary,
                        LineKind::Command => pal.accent,
                        LineKind::Error => pal.danger,
                        LineKind::Success => pal.success,
                    };
                    div()
                        .font_family(theme::FONT_MONO)
                        .text_size(px(12.0))
                        .text_color(color)
                        .when(wrap, |d| d.whitespace_normal())
                        .when(!wrap, |d| d.whitespace_nowrap())
                        .child(line.text.clone())
                        .into_any_element()
                })
                .collect();
            scroll_area_with(
                "console_scroll",
                self.console_scroll.clone(),
                &pal,
                cx.entity(),
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .px(px(tokens::SPACE_3))
                    .py(px(tokens::SPACE_3))
                    .when(wrap, |d| d.w_full())
                    .when(!wrap, |d| d.flex_none())
                    .children(rows),
            )
            .flex_1()
            .min_h(px(0.0))
            .into_any_element()
        };

        let bottom_gap = if active { 0.0 } else { tokens::SPACE_3 };
        let mut console = div()
            .id(crate::components::eid(format!("console_panel:{server_id}")))
            .group("console")
            .flex_1()
            .min_h(px(0.0))
            .mx(px(tokens::PAGE_PADDING_X))
            .mb(px(bottom_gap))
            .p(px(tokens::SPACE_1))
            .flex()
            .flex_col()
            .rounded(px(tokens::RADIUS_LG))
            .bg(pal.console_bg)
            .border_1()
            .border_color(pal.border)
            .child(output);
        if copy_enabled && !lines.is_empty() {
            let weak_copy = weak.clone();
            let copy_text = lines
                .iter()
                .map(|line| line.text.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            let copy_btn = button(
                "console_copy",
                "",
                Some(Icon::Copy),
                ButtonVariant::Icon,
                ButtonSize::Md,
                &pal,
                true,
            )
            .tooltip(tooltip(t(lang, "copy_console"), &pal))
            .on_click(move |_, _, cx| {
                let text = copy_text.clone();
                let _ = weak_copy.update(cx, |app, cx| {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
                    app.push_toast(cx, ToastKind::Success, t(app.lang, "console_copied"));
                });
            });
            console = console.child(
                div()
                    .absolute()
                    .top(px(10.0))
                    .right(px(14.0))
                    .opacity(0.0)
                    .group_hover("console", |s| s.opacity(1.0))
                    .rounded(px(tokens::RADIUS_MD))
                    .bg(pal.popup_bg)
                    .border_1()
                    .border_color(pal.border)
                    .child(copy_btn),
            );
        }

        let mut column = div().size_full().flex().flex_col().child(console);

        if active {
            let cmd_state = self.input(
                "console_command",
                &self.console_input.clone(),
                t(lang, "command_placeholder"),
                window,
                cx,
            );
            let weak_send = weak.clone();
            let id_send = server_id.to_string();
            let weak_clear = weak.clone();
            let id_clear = server_id.to_string();
            let row = div()
                .flex_1()
                .flex()
                .items_center()
                .gap(px(tokens::SPACE_2))
                .child(input_field(&cmd_state, &pal, window, cx).flex_1())
                .child(
                    button(
                        "console_send",
                        t(lang, "send"),
                        None,
                        ButtonVariant::Primary,
                        ButtonSize::Md,
                        &pal,
                        true,
                    )
                    .on_click(move |_, _, cx| {
                        let _ = weak_send.update(cx, |app, cx| {
                            app.send_console_command(cx, &id_send);
                        });
                    }),
                )
                .child(
                    button(
                        "console_clear",
                        t(lang, "clear"),
                        None,
                        ButtonVariant::Secondary,
                        ButtonSize::Md,
                        &pal,
                        true,
                    )
                    .on_click(move |_, _, cx| {
                        let _ = weak_clear.update(cx, |app, cx| {
                            app.processes.clear_console(&id_clear);
                            cx.notify();
                        });
                    }),
                );
            column = column.child(footer_bar(&pal, row));
        }

        column.into_any_element()
    }

    pub(crate) fn commit_rename(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
        server_id: &str,
    ) {
        let Some((_, buf)) = self.renaming.clone() else {
            return;
        };
        let lang = self.lang;
        match server_ops::rename_server(&mut self.servers, server_id, &buf) {
            Ok(()) => {
                self.renaming = None;
                self.push_toast(cx, ToastKind::Success, t(lang, "server_renamed"));
            }
            Err(key) => {
                self.push_toast(cx, ToastKind::Error, t(lang, key));
            }
        }
    }
}
