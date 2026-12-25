use egui::{
    Color32, CornerRadius, Id, Pos2, Rect, ScrollArea, Sense, Ui, Vec2,
};

use super::super::{App, Screen, ToastKind};
use crate::i18n::t;
use crate::icons::{self, Icon};
use crate::model::{Server, ServerStatus};
use crate::server_ops;
use crate::theme::{self, Palette};
use crate::components::{self, tokens, ButtonVariant, TileTone};

#[derive(Clone, Copy)]
enum CardAction {
    Open,
    Toggle,
    Folder,
    Delete,
}

fn sort_key_name(s: &Server) -> String {
    s.name.to_lowercase()
}

fn status_dot(pal: &Palette, status: ServerStatus, now: f64) -> Color32 {
    match status {
        ServerStatus::Running => pal.success,
        ServerStatus::Starting | ServerStatus::Stopping => {
            if (now * 5.0).sin() > 0.0 {
                pal.accent
            } else {
                pal.status_gray
            }
        }
        ServerStatus::Error => pal.danger,
        ServerStatus::Stopped => pal.status_gray,
    }
}

impl App {
    pub(super) fn servers_screen(&mut self, ui: &mut Ui) {
        let pal = self.palette;
        let lang = self.lang;
        ui.add_space(tokens::PAGE_PADDING_TOP);
        let mut open_create = false;
        components::align_items::row(ui, tokens::SPACE_2, |ui| {
            ui.add_space(tokens::PAGE_PADDING_X);
            let create_label = t(lang, "create_server");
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
            let sort_w = components::dropdown_width(ui, &sort_items);
            let filter_w = components::dropdown_width(ui, &filter_items);

            // Lay out from the right so the search field takes the remaining width.
            components::align_items::trailing(ui, tokens::SPACE_2, |ui| {
                ui.add_space(tokens::PAGE_PADDING_X);
                if components::button(
                    ui,
                    &pal,
                    create_label,
                    Some(Icon::Plus),
                    ButtonVariant::Primary,
                )
                .clicked()
                {
                    open_create = true;
                }
                if let Some(i) = components::dropdown(
                    ui,
                    &pal,
                    Id::unique("servers_filter"),
                    &filter_items[self.filter_idx.min(filter_items.len() - 1)],
                    filter_w,
                    &filter_items,
                ) {
                    self.filter_idx = i;
                }
                if let Some(i) = components::dropdown(
                    ui,
                    &pal,
                    Id::unique("servers_sort"),
                    &sort_items[self.sort_idx.min(sort_items.len() - 1)],
                    sort_w,
                    &sort_items,
                ) {
                    self.sort_idx = i;
                }
                let search_w = ui.available_width().max(80.0);
                components::text_input(
                    ui,
                    &pal,
                    Id::unique("servers_search"),
                    &mut self.search,
                    t(lang, "search_placeholder"),
                    search_w,
                );
            });
        });
        if open_create {
            self.create_form.reset_error();
            self.screen = Screen::CreateServer;
        }
        ui.add_space(tokens::SPACE_3);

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

        if filtered.is_empty() {
            components::empty_state(
                ui,
                &pal,
                Icon::Server,
                t(lang, "no_servers"),
                t(lang, "create_first_server"),
            );
            return;
        }

        let mut action: Option<(String, CardAction)> = None;
        ScrollArea::vertical()
            .id_salt("servers_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(2.0);
                for &idx in &filtered {
                    ui.horizontal(|ui| {
                        ui.add_space(tokens::PAGE_PADDING_X);
                        let width = (ui.available_width() - tokens::PAGE_PADDING_X).max(100.0);
                        let card = components::list_card(
                            ui,
                            &pal,
                            width,
                            tokens::LIST_ITEM_HEIGHT,
                        );
                        let rect = card.rect;
                        let resp = card.response;
                        let hovered = card.hovered;

                        let server = &self.servers[idx];
                        let status = self.processes.status(&server.id);
                        let active = matches!(
                            status,
                            ServerStatus::Starting | ServerStatus::Running | ServerStatus::Stopping
                        );
                        let now = ui.input(|i| i.time);

                        // Leading icon tile.
                        let tile = Rect::from_center_size(
                            Pos2::new(
                                rect.left() + tokens::LIST_PADDING_X + 21.0,
                                rect.center().y,
                            ),
                            Vec2::splat(42.0),
                        );
                        components::paint_tile(
                            ui.painter(),
                            tile,
                            &pal,
                            TileTone::Neutral,
                            Icon::Cube,
                            22.0,
                        );

                        // Right side controls geometry.
                        let cy = rect.center().y;
                        // Trailing controls: chevron and status dot are always visible;
                        // row buttons appear on hover to the left of the dot.
                        let edge = rect.right() - tokens::LIST_PADDING_X;
                        let chevron_rect =
                            Rect::from_center_size(Pos2::new(edge - 9.0, cy), Vec2::splat(18.0));
                        let dot_pos = Pos2::new(chevron_rect.left() - 12.0, cy);
                        let trash_rect = Rect::from_center_size(
                            Pos2::new(
                                dot_pos.x - tokens::SPACE_3 - tokens::ICON_BUTTON_SIZE / 2.0,
                                cy,
                            ),
                            Vec2::splat(tokens::ICON_BUTTON_SIZE),
                        );
                        let folder_rect = Rect::from_center_size(
                            Pos2::new(
                                trash_rect.left() - tokens::SPACE_1 - tokens::ICON_BUTTON_SIZE / 2.0,
                                cy,
                            ),
                            Vec2::splat(tokens::ICON_BUTTON_SIZE),
                        );
                        let play_rect = Rect::from_center_size(
                            Pos2::new(
                                folder_rect.left() - tokens::SPACE_2 - tokens::BUTTON_HEIGHT / 2.0,
                                cy,
                            ),
                            Vec2::splat(tokens::BUTTON_HEIGHT),
                        );

                        let trash_resp = ui.interact(
                            trash_rect,
                            Id::unique(("card_trash", idx)),
                            Sense::click(),
                        );
                        let folder_resp = ui.interact(
                            folder_rect,
                            Id::unique(("card_folder", idx)),
                            Sense::click(),
                        );
                        let play_resp = ui.interact(
                            play_rect,
                            Id::unique(("card_play", idx)),
                            Sense::click(),
                        );

                        // All row buttons stay hidden until the pointer is over the row.
                        // `hovered` comes from the card rectangle in `list_card`, so it
                        // stays true while the pointer is on one of the buttons themselves.
                        let reveal = hovered;
                        if reveal {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if reveal {
                            for (r, resp) in [(trash_rect, &trash_resp), (folder_rect, &folder_resp)] {
                                if resp.hovered() {
                                    ui.painter().rect_filled(
                                        r,
                                        CornerRadius::same(theme::RADIUS_MD),
                                        pal.hover,
                                    );
                                }
                            }
                        }
                        if reveal {
                            icons::draw(
                                ui.painter(),
                                Rect::from_center_size(trash_rect.center(), Vec2::splat(tokens::ICON_SIZE)),
                                Icon::Trash,
                                if trash_resp.hovered() {
                                    pal.danger
                                } else {
                                    pal.text_tertiary
                                },
                                1.7,
                            );
                        }
                        if reveal {
                            icons::draw(
                                ui.painter(),
                                Rect::from_center_size(folder_rect.center(), Vec2::splat(tokens::ICON_SIZE)),
                                Icon::Folder,
                                if folder_resp.hovered() {
                                    pal.text
                                } else {
                                    pal.text_tertiary
                                },
                                1.7,
                            );
                        }

                        // Play / stop button appears together with the other buttons.
                        if reveal {
                            let play_hover = play_resp.hovered();
                            let (play_bg, play_fg_bg, play_icon) = if active {
                                if play_hover {
                                    (pal.danger_fill, Color32::WHITE, Icon::Stop)
                                } else {
                                    (pal.danger_soft(), pal.danger, Icon::Stop)
                                }
                            } else if play_hover {
                                (pal.accent, pal.on_accent, Icon::Play)
                            } else {
                                (pal.hover, pal.text_secondary, Icon::Play)
                            };
                            ui.painter()
                                .circle_filled(play_rect.center(), 16.0, play_bg);
                            icons::draw(
                                ui.painter(),
                                Rect::from_center_size(play_rect.center(), Vec2::splat(16.0)),
                                play_icon,
                                play_fg_bg,
                                1.8,
                            );
                        }

                        // Status dot with a soft halo while the server is active.
                        let dot_color = status_dot(&pal, status, now);
                        if status != ServerStatus::Stopped {
                            let halo = Color32::from_rgba_unmultiplied(
                                dot_color.r(),
                                dot_color.g(),
                                dot_color.b(),
                                if pal.is_dark { 0x38 } else { 0x26 },
                            );
                            ui.painter().circle_filled(dot_pos, 8.0, halo);
                        }
                        ui.painter().circle_filled(dot_pos, 4.0, dot_color);

                        // Chevron is navigation, not a button: it never hides.
                        icons::draw(
                            ui.painter(),
                            Rect::from_center_size(chevron_rect.center(), Vec2::splat(tokens::ICON_SIZE)),
                            Icon::ChevronRight,
                            if reveal {
                                pal.text_secondary
                            } else {
                                pal.text_tertiary
                            },
                            1.7,
                        );

                        // Text block: LIST_PADDING_X + tile + gap from the border.
                        let text_x = rect.left()
                            + tokens::LIST_PADDING_X
                            + 42.0
                            + tokens::LIST_TILE_GAP;
                        let text_right = play_rect.left() - tokens::SPACE_3;
                        let title_rect = Rect::from_min_max(
                            Pos2::new(text_x, rect.top() + 14.0),
                            Pos2::new(text_right, rect.top() + 36.0),
                        );
                        components::align_text::paint_truncated_in(
                            ui.painter(),
                            title_rect,
                            &server.name,
                            tokens::heading(),
                            pal.text,
                            components::TextAnchor::Left,
                        );
                        // Quiet metadata line: version · loader · port.
                        let chip_y = rect.top() + 48.0;
                        let meta_font = tokens::caption_medium();
                        let mut cx = text_x;
                        let meta_part = |text: &str, color: Color32, cx: &mut f32| {
                            let w = components::align_text::width(ui.painter(), text, meta_font.clone());
                            components::align_text::paint_left(
                                ui.painter(),
                                *cx,
                                chip_y,
                                text,
                                meta_font.clone(),
                                color,
                            );
                            *cx += w;
                        };
                        meta_part(&server.mc_version, pal.text_secondary, &mut cx);
                        cx += 6.0;
                        meta_part("·", pal.text_tertiary, &mut cx);
                        cx += 6.0;
                        meta_part(server.loader_type().display_name(), pal.text_secondary, &mut cx);
                        cx += 6.0;
                        meta_part("·", pal.text_tertiary, &mut cx);
                        cx += 6.0;
                        let port_text = format!("{} {}", t(lang, "port"), server.port);
                        if cx + 60.0 < text_right - 8.0 {
                            meta_part(&port_text, pal.text_tertiary, &mut cx);
                        }

                        if trash_resp.clicked() {
                            action = Some((server.id.clone(), CardAction::Delete));
                        } else if folder_resp.clicked() {
                            action = Some((server.id.clone(), CardAction::Folder));
                        } else if play_resp.clicked() {
                            action = Some((server.id.clone(), CardAction::Toggle));
                        } else if resp.clicked() {
                            action = Some((server.id.clone(), CardAction::Open));
                        }
                    });
                    ui.add_space(8.0);
                }
                ui.add_space(10.0);
            });

        if let Some((id, act)) = action {
            match act {
                CardAction::Open => {
                    self.console_input.clear();
                    self.detail_tab = 0;
                    self.screen = Screen::ServerDetail(id);
                }
                CardAction::Toggle => self.toggle_server(ui.ctx(), &id),
                CardAction::Folder => {
                    if let Some(s) = self.servers.iter().find(|s| s.id == id) {
                        if server_ops::open_folder(&s.path).is_err() {
                            self.push_toast(ui.ctx(), ToastKind::Error, t(lang, "err_open_folder"));
                        }
                    }
                }
                CardAction::Delete => self.pending_delete = Some(id),
            }
        }
    }
}
