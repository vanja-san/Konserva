use gpui::{
    AnyElement, Context, FontWeight, IntoElement, MouseButton, Window, div, prelude::*, px,
};

use super::super::{App, Screen, ServerContextMenu, ToastKind};
use crate::components::button::{ButtonSize, ButtonVariant, button};
use crate::components::tokens;
use crate::components::{TileTone, eid_n, scroll_area, tooltip};
use crate::components::{dropdown, dropdown_width};
use crate::components::{empty_state, search_field, tile};
use crate::i18n::t;
use crate::icons::{self, Icon};
use crate::model::{Server, ServerStatus};
use crate::server_ops;
use crate::theme::Palette;

fn sort_key_name(s: &Server) -> String {
    s.name.to_lowercase()
}

/// Dot color and halo alpha for a server status. Starting/Stopping pulse the
/// halo smoothly (one breath every 1.4 s) instead of flipping colors.
fn status_dot(pal: &Palette, status: ServerStatus, now: f64) -> (gpui::Hsla, f32) {
    let base_halo = if pal.is_dark {
        0x38 as f32 / 255.0
    } else {
        0x26 as f32 / 255.0
    };
    match status {
        ServerStatus::Running => (pal.success, base_halo),
        ServerStatus::Starting | ServerStatus::Stopping => {
            let phase = ((now / 1.4) as f32) * std::f32::consts::TAU;
            let breath =
                crate::theme::ease_in_out(0.5 + 0.5 * (phase - std::f32::consts::FRAC_PI_2).sin());
            (pal.accent, 0.10 + breath * 0.40)
        }
        ServerStatus::Error => (pal.danger, base_halo),
        ServerStatus::Stopped => (pal.status_gray, 0.0),
    }
}

impl App {
    pub(crate) fn servers_screen(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let pal = self.palette;
        let lang = self.lang;
        let weak = cx.entity().downgrade();

        let sort_items = vec![
            t(lang, "sort_name").to_string(),
            t(lang, "sort_status").to_string(),
            t(lang, "sort_type").to_string(),
            t(lang, "sort_version").to_string(),
        ];
        let filter_items = vec![
            t(lang, "filter_all_types").to_string(),
            "Vanilla".to_string(),
            "Forge".to_string(),
            "NeoForge".to_string(),
            "Fabric".to_string(),
            "Quilt".to_string(),
            "Paper".to_string(),
            t(lang, "filter_all_servers").to_string(),
            t(lang, "filter_running").to_string(),
            t(lang, "filter_stopped").to_string(),
        ];
        let sort_w = dropdown_width(&sort_items);
        let filter_w = dropdown_width(&filter_items);
        let sort_selected = self.sort_idx.min(sort_items.len() - 1);
        let filter_selected = self.filter_idx.min(filter_items.len() - 1);
        let sort_current = sort_items[sort_selected].clone();
        let filter_current = filter_items[filter_selected].clone();

        let search_state = self.input(
            "servers_search",
            &self.search.clone(),
            t(lang, "search_placeholder"),
            window,
            cx,
        );
        let has_search = !self.search.is_empty();
        let weak_clear = weak.clone();

        // Top row: search field, sort, filter, create button.
        let top_row = div()
            .w_full()
            .px(px(tokens::PAGE_PADDING_X))
            .pt(px(tokens::PAGE_PADDING_TOP))
            .flex()
            .items_center()
            .gap(px(tokens::SPACE_2))
            .child(
                search_field(
                    &search_state,
                    &pal,
                    has_search,
                    move |_, _, cx| {
                        let _ = weak_clear.update(cx, |app, cx| {
                            app.search.clear();
                            app.queue_input("servers_search", "");
                            cx.notify();
                        });
                    },
                    window,
                    cx,
                )
                .flex_1(),
            )
            .child({
                let weak = weak.clone();
                dropdown(
                    "servers_sort",
                    sort_current,
                    sort_selected,
                    sort_w,
                    sort_items,
                    self.open_popup == Some("servers_sort"),
                    &pal,
                    true,
                    move |open, _, cx| {
                        let _ = weak.update(cx, |app, cx| {
                            if open {
                                app.open_popup = Some("servers_sort");
                            } else if app.open_popup == Some("servers_sort") {
                                app.open_popup = None;
                            }
                            cx.notify();
                        });
                    },
                    {
                        let weak = this_weak(cx);
                        move |idx, _, cx| {
                            let _ = weak.update(cx, |app, cx| {
                                app.sort_idx = idx;
                                app.open_popup = None;
                                cx.notify();
                            });
                        }
                    },
                )
            })
            .child({
                let weak = weak.clone();
                dropdown(
                    "servers_filter",
                    filter_current,
                    filter_selected,
                    filter_w,
                    filter_items,
                    self.open_popup == Some("servers_filter"),
                    &pal,
                    true,
                    move |open, _, cx| {
                        let _ = weak.update(cx, |app, cx| {
                            if open {
                                app.open_popup = Some("servers_filter");
                            } else if app.open_popup == Some("servers_filter") {
                                app.open_popup = None;
                            }
                            cx.notify();
                        });
                    },
                    {
                        let weak = this_weak(cx);
                        move |idx, _, cx| {
                            let _ = weak.update(cx, |app, cx| {
                                app.filter_idx = idx;
                                app.open_popup = None;
                                cx.notify();
                            });
                        }
                    },
                )
            })
            .child({
                let weak = weak.clone();
                button(
                    "servers_create",
                    t(lang, "create_server"),
                    Some(Icon::Plus),
                    ButtonVariant::Primary,
                    ButtonSize::Md,
                    &pal,
                    true,
                )
                .on_click(move |_, window, cx| {
                    let _ = weak.update(cx, |app, cx| {
                        app.create_form.reset_error();
                        app.show_create = true;
                        app.open_popup = None;
                        let _ = window;
                        cx.notify();
                    });
                })
            });

        // Filtering and sorting.
        let mut filtered: Vec<usize> = self
            .servers
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                let q = self.search.trim().to_lowercase();
                let matches_search = q.is_empty()
                    || s.name.to_lowercase().contains(&q)
                    || s.mc_version.to_lowercase().contains(&q);
                let matches_filter = match self.filter_idx {
                    1..=6 => (self.filter_idx - 1) as u8 == s.loader_type() as u8,
                    8 => matches!(
                        self.processes.status(&s.id),
                        ServerStatus::Starting | ServerStatus::Running | ServerStatus::Stopping
                    ),
                    9 => matches!(
                        self.processes.status(&s.id),
                        ServerStatus::Stopped | ServerStatus::Error
                    ),
                    _ => true,
                };
                matches_search && matches_filter
            })
            .map(|(i, _)| i)
            .collect();

        filtered.sort_by(|&a, &b| {
            let sa = &self.servers[a];
            let sb = &self.servers[b];
            let ord = match self.sort_idx {
                1 => {
                    let rank = |st: ServerStatus| match st {
                        ServerStatus::Running => 0,
                        ServerStatus::Starting => 1,
                        ServerStatus::Stopping => 2,
                        ServerStatus::Error => 3,
                        ServerStatus::Stopped => 4,
                    };
                    rank(self.processes.status(&sa.id)).cmp(&rank(self.processes.status(&sb.id)))
                }
                2 => (sa.loader_type() as u8).cmp(&(sb.loader_type() as u8)),
                3 => sa.mc_version.cmp(&sb.mc_version),
                _ => std::cmp::Ordering::Equal,
            };
            ord.then_with(|| sort_key_name(sa).cmp(&sort_key_name(sb)))
        });

        let body: AnyElement =
            if filtered.is_empty() {
                empty_state(
                    &pal,
                    Icon::Server,
                    t(lang, "no_servers"),
                    t(lang, "create_first_server"),
                )
                .into_any_element()
            } else {
                let now = self.now();
                let mut cards: Vec<AnyElement> = Vec::with_capacity(filtered.len());
                for &idx in &filtered {
                    let server = &self.servers[idx];
                    let status = self.processes.status(&server.id);
                    let active = matches!(
                        status,
                        ServerStatus::Starting | ServerStatus::Running | ServerStatus::Stopping
                    );
                    let id = server.id.clone();
                    let (dot_color, halo_alpha) = status_dot(&pal, status, now);

                    let weak_toggle = weak.clone();
                    let id_toggle = id.clone();
                    let play = {
                        let (bg, hover_bg, fg, icon) = if active {
                            (
                                pal.danger_fill,
                                pal.danger_fill_hover,
                                crate::theme::c(0xFFFFFF),
                                Icon::Stop,
                            )
                        } else {
                            (
                                pal.accent_soft(),
                                pal.accent.opacity(0.28),
                                pal.accent,
                                Icon::Play,
                            )
                        };
                        let play_tip = if active {
                            t(lang, "stop")
                        } else {
                            t(lang, "play")
                        };
                        gpui_base::Button::new(eid_n("card_play", idx))
                            .size(px(PLAY_SIZE))
                            .rounded(px(PLAY_SIZE / 2.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(bg)
                            .cursor(gpui::CursorStyle::PointingHand)
                            .hover(move |s| s.bg(hover_bg))
                            .tooltip(tooltip(play_tip, &pal))
                            .on_click(move |_, _, cx| {
                                cx.stop_propagation();
                                let _ = weak_toggle.update(cx, |app, cx| {
                                    app.toggle_server(cx, &id_toggle);
                                });
                            })
                            .child(icons::icon(icon, 14.0, fg, 1.9).into_any_element())
                    };

                    const PLAY_SIZE: f32 = 28.0;
                    let weak_open = weak.clone();
                    let id_open = id.clone();
                    let weak_menu = weak.clone();
                    let id_menu = id.clone();

                    let status_label = match status {
                        ServerStatus::Running => t(lang, "status_running"),
                        ServerStatus::Starting => t(lang, "status_starting"),
                        ServerStatus::Stopping => t(lang, "status_stopping"),
                        ServerStatus::Error => t(lang, "status_error"),
                        ServerStatus::Stopped => t(lang, "status_stopped"),
                    };
                    let dot_el = div()
                        .id(eid_n("card_status", idx))
                        .tooltip(tooltip(status_label, &pal))
                        .size(px(16.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(tokens::RADIUS_LG))
                        .bg(dot_color.opacity(halo_alpha))
                        .child(
                            div()
                                .size(px(8.0))
                                .rounded(px(tokens::RADIUS_SM))
                                .bg(dot_color),
                        );

                    cards.push(
                        div()
                            .id(eid_n("server-card", idx))
                            .group("server-card")
                            .w_full()
                            .h(px(tokens::LIST_ITEM_HEIGHT))
                            .mb(px(6.0))
                            .px(px(tokens::LIST_PADDING_X))
                            .flex()
                            .items_center()
                            .gap(px(tokens::LIST_TILE_GAP))
                            .rounded(px(tokens::RADIUS_LG))
                            .bg(pal.card)
                            .border_1()
                            .border_color(pal.card)
                            .cursor(gpui::CursorStyle::PointingHand)
                            .hover(move |s| s.bg(pal.card_hover).border_color(pal.border))
                            .on_click(move |_, _, cx| {
                                let _ = weak_open.update(cx, |app, cx| {
                                    app.console_input.clear();
                                    app.queue_input("console_command", "");
                                    app.detail_tab = 0;
                                    app.screen = Screen::ServerDetail(id_open.clone());
                                    app.open_popup = None;
                                    app.server_context_menu = None;
                                    cx.notify();
                                });
                            })
                            .on_aux_click(move |ev, _, cx| {
                                if !ev.is_right_click() {
                                    return;
                                }
                                let pos = ev.position();
                                cx.stop_propagation();
                                let _ = weak_menu.update(cx, |app, cx| {
                                    app.open_popup = None;
                                    app.server_context_menu = Some(ServerContextMenu {
                                        server_id: id_menu.clone(),
                                        x: f32::from(pos.x),
                                        y: f32::from(pos.y),
                                    });
                                    cx.notify();
                                });
                            })
                            // Out of flow so the status stripe does not widen the gap before the icon.
                            .child(
                                div()
                                    .absolute()
                                    .left(px(4.0))
                                    .top(px(0.0))
                                    .bottom(px(0.0))
                                    .flex()
                                    .items_center()
                                    .child(div().w(px(3.0)).h(px(18.0)).rounded(px(2.0)).bg(
                                        if status != ServerStatus::Stopped {
                                            dot_color
                                        } else {
                                            gpui::transparent_black()
                                        },
                                    )),
                            )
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
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_ellipsis()
                                            .text_size(px(tokens::HEADING_SIZE))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(pal.text)
                                            .child(server.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_size(px(tokens::CAPTION_SIZE))
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(
                                                div()
                                                    .text_color(pal.text_secondary)
                                                    .child(server.mc_version.clone()),
                                            )
                                            .child(div().text_color(pal.text_tertiary).child("·"))
                                            .child(
                                                div()
                                                    .text_color(pal.text_secondary)
                                                    .child(server.loader_type().display_name()),
                                            )
                                            .child(div().text_color(pal.text_tertiary).child("·"))
                                            .child(div().text_color(pal.text_tertiary).child(
                                                format!("{} {}", t(lang, "port"), server.port),
                                            )),
                                    ),
                            )
                            .child(play)
                            .child(dot_el)
                            .child(
                                icons::icon(Icon::ChevronRight, 17.0, pal.text_tertiary, 1.7)
                                    .into_any_element(),
                            )
                            .into_any_element(),
                    );
                }
                scroll_area(
                    "servers_scroll",
                    &pal,
                    cx.entity(),
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .pt(px(tokens::SPACE_3))
                        .pb(px(10.0))
                        .px(px(tokens::PAGE_PADDING_X))
                        .children(cards),
                )
                .flex_1()
                .min_h(px(0.0))
                .into_any_element()
            };

        div()
            .size_full()
            .flex()
            .flex_col()
            .child(top_row)
            .child(div().flex_1().min_h(px(0.0)).flex().flex_col().child(body))
    }

    pub(crate) fn server_context_menu_layer(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let menu = self.server_context_menu.as_ref()?;
        if self.screen != Screen::Servers || !self.servers.iter().any(|s| s.id == menu.server_id) {
            return None;
        }
        let pal = self.palette;
        let lang = self.lang;
        const MENU_WIDTH: f32 = 176.0;
        const MENU_ITEM_HEIGHT: f32 = 28.0;
        const MENU_GAP: f32 = 1.0;
        let padding = tokens::POPUP_PADDING;
        let menu_height = padding * 2.0 + MENU_ITEM_HEIGHT * 2.0 + MENU_GAP + 2.0;
        let viewport = window.viewport_size();
        let x = menu
            .x
            .clamp(0.0, (f32::from(viewport.width) - MENU_WIDTH).max(0.0));
        let y = menu
            .y
            .clamp(0.0, (f32::from(viewport.height) - menu_height).max(0.0));

        let id_folder = menu.server_id.clone();
        let weak_folder = cx.entity().downgrade();
        let folder_item = div()
            .id("server_ctx_folder")
            .h(px(MENU_ITEM_HEIGHT))
            .px(px(8.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .rounded(px(tokens::RADIUS_MD))
            .cursor(gpui::CursorStyle::PointingHand)
            .text_size(px(tokens::CAPTION_SIZE))
            .text_color(pal.text)
            .hover(move |s| s.bg(pal.hover))
            .child(icons::icon(Icon::Folder, 15.0, pal.text_secondary, 1.7).into_any_element())
            .child(t(lang, "open_folder").to_string())
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                let _ = weak_folder.update(cx, |app, cx| {
                    app.server_context_menu = None;
                    if let Some(s) = app.servers.iter().find(|s| s.id == id_folder)
                        && server_ops::open_folder(&s.path).is_err()
                    {
                        let msg = t(app.lang, "err_open_folder");
                        app.push_toast(cx, ToastKind::Error, msg);
                    }
                    cx.notify();
                });
            });

        let id_delete = menu.server_id.clone();
        let weak_delete = cx.entity().downgrade();
        let delete_item = div()
            .id("server_ctx_delete")
            .h(px(MENU_ITEM_HEIGHT))
            .px(px(8.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .rounded(px(tokens::RADIUS_MD))
            .cursor(gpui::CursorStyle::PointingHand)
            .text_size(px(tokens::CAPTION_SIZE))
            .text_color(pal.danger)
            .hover(move |s| s.bg(pal.danger_soft()))
            .child(icons::icon(Icon::Trash, 15.0, pal.danger, 1.7).into_any_element())
            .child(t(lang, "delete").to_string())
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                let _ = weak_delete.update(cx, |app, cx| {
                    app.server_context_menu = None;
                    app.pending_delete = Some(id_delete.clone());
                    cx.notify();
                });
            });

        let panel = div()
            .id("server_context_menu")
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(MENU_WIDTH))
            .p(px(padding))
            .flex()
            .flex_col()
            .gap(px(MENU_GAP))
            .rounded(px(tokens::RADIUS_LG))
            .bg(pal.popup_bg)
            .border_1()
            .border_color(pal.border_strong)
            .shadow_lg()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Middle, |_, _, cx| cx.stop_propagation())
            .child(folder_item)
            .child(delete_item);

        let weak_left = cx.entity().downgrade();
        let weak_right = cx.entity().downgrade();
        Some(
            div()
                .absolute()
                .inset_0()
                .occlude()
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    let _ = weak_left.update(cx, |app, cx| {
                        app.server_context_menu = None;
                        cx.notify();
                    });
                })
                .on_mouse_down(MouseButton::Right, move |_, _, cx| {
                    let _ = weak_right.update(cx, |app, cx| {
                        app.server_context_menu = None;
                        cx.notify();
                    });
                })
                .child(panel)
                .into_any_element(),
        )
    }
}

fn this_weak(cx: &mut Context<App>) -> gpui::WeakEntity<App> {
    cx.entity().downgrade()
}
