use egui::{
    Align, CornerRadius, Frame, Id, Layout, Margin, Pos2, Rect, RichText, ScrollArea, Sense,
    Ui, Vec2,
};

use super::super::{App, Screen, ToastKind};
use crate::i18n::t;
use crate::icons::{self, Icon};
use crate::model::{ModLoaderType, ServerStatus};
use crate::process::LineKind;
use crate::server_ops;
use crate::theme;
use crate::components::{self, tokens, ButtonVariant};

impl App {
    pub(super) fn server_detail_screen(&mut self, ui: &mut Ui, server_id: &str) {
        let pal = self.palette;
        let lang = self.lang;
        let Some(server) = self.servers.iter().find(|s| s.id == server_id).cloned() else {
            self.screen = Screen::Servers;
            return;
        };

        let renaming_this = matches!(&self.renaming, Some((id, _)) if id == server_id);
        let status = self.processes.status(&server.id);
        let active = matches!(
            status,
            ServerStatus::Starting | ServerStatus::Running | ServerStatus::Stopping
        );

        ui.add_space(tokens::PAGE_PADDING_TOP);
        ui.horizontal(|ui| {
            ui.add_space(tokens::PAGE_PADDING_X);
            if renaming_this {
                let mut buf = self
                    .renaming
                    .as_ref()
                    .map(|(_, b)| b.clone())
                    .unwrap_or_default();
                let resp = components::text_input(
                    ui,
                    &pal,
                    Id::unique("rename_input"),
                    &mut buf,
                    &server.name,
                    230.0,
                );
                if let Some((_, b)) = self.renaming.as_mut() {
                    *b = buf.clone();
                }
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    self.commit_rename(ui.ctx(), server_id);
                }
                ui.add_space(4.0);
                if components::button(ui, &pal, "", Some(Icon::Check), ButtonVariant::Primary).clicked()
                {
                    self.commit_rename(ui.ctx(), server_id);
                }
                ui.add_space(4.0);
                if components::button(ui, &pal, "", Some(Icon::Close), ButtonVariant::Secondary)
                    .clicked()
                {
                    self.renaming = None;
                }
            } else {
                components::align_items::column(ui, tokens::SPACE_1, |ui| {
                    let (name_rect, _) =
                        ui.allocate_exact_size(Vec2::new(300.0, 24.0), Sense::hover());
                    components::align_text::paint_truncated_in(
                        ui.painter(),
                        name_rect,
                        &server.name,
                        tokens::title(),
                        pal.text,
                        components::TextAnchor::Left,
                    );
                    // Quiet metadata line: version · loader · port.
                    components::align_items::row(ui, 6.0, |ui| {
                        let meta = |ui: &mut Ui, text: String, color| {
                            ui.label(RichText::new(text).font(tokens::caption_medium()).color(color));
                        };
                        meta(ui, server.mc_version.clone(), pal.text_secondary);
                        meta(ui, "·".to_string(), pal.text_tertiary);
                        meta(ui, server.loader_type().display_name().to_string(), pal.text_secondary);
                        meta(ui, "·".to_string(), pal.text_tertiary);
                        meta(
                            ui,
                            format!("{} {}", t(lang, "port"), server.port),
                            pal.text_tertiary,
                        );
                    });
                });
            }

            components::align_items::trailing(ui, tokens::ACTION_GAP, |ui| {
                ui.add_space(tokens::PAGE_PADDING_X);
                if components::icon_button(ui, &pal, Icon::Trash, true).clicked() {
                    self.pending_delete = Some(server.id.clone());
                }
                if components::icon_button(ui, &pal, Icon::Folder, false).clicked() {
                    if server_ops::open_folder(&server.path).is_err() {
                        self.push_toast(ui.ctx(), ToastKind::Error, t(lang, "err_open_folder"));
                    }
                }
                ui.add_space(tokens::SPACE_2);
                let label = if active { t(lang, "stop") } else { t(lang, "play") };
                let icon = if active { Icon::Stop } else { Icon::Play };
                if components::button(ui, &pal, label, Some(icon), ButtonVariant::Primary).clicked() {
                    self.toggle_server(ui.ctx(), &server.id);
                }
            });
        });

        ui.add_space(tokens::SPACE_3);

        // Tab bar
        let addons_label = match server.loader_type() {
            ModLoaderType::Paper => Some(t(lang, "tab_plugins")),
            ModLoaderType::Vanilla => None,
            _ => Some(t(lang, "tab_mods")),
        };
        if self.detail_tab == 1 && addons_label.is_none() {
            self.detail_tab = 0;
        }
        // Page switcher as one segmented control: console, add-ons, settings, properties.
        let mut items: Vec<components::Segment> =
            vec![components::Segment::text(t(lang, "tab_console"))];
        let mut tab_ids: Vec<usize> = vec![0];
        if let Some(label) = addons_label {
            items.push(components::Segment::text(label));
            tab_ids.push(1);
        }
        items.push(components::Segment::icon(Icon::Gear));
        tab_ids.push(2);
        items.push(components::Segment::icon(Icon::File));
        tab_ids.push(3);
        let selected = tab_ids
            .iter()
            .position(|&id| id == self.detail_tab)
            .unwrap_or(0);
        let mut chosen: Option<usize> = None;
        // Full-width switcher: text tabs fill the bar, icon tabs sit at the right edge.
        let bar_w = (ui.available_width() - 2.0 * tokens::PAGE_PADDING_X).max(120.0);
        ui.horizontal(|ui| {
            ui.add_space(tokens::PAGE_PADDING_X);
            if let Some(i) = components::segmented(
                ui,
                &pal,
                Id::unique("detail_pages"),
                selected,
                &items,
                bar_w,
            ) {
                chosen = Some(tab_ids[i]);
            }
        });
        if let Some(id) = chosen {
            if id == 3 {
                self.load_properties(&server.id, Some(super::PropStatus::Loaded));
            }
            self.detail_tab = id;
        }
        ui.add_space(tokens::SPACE_3);

        match self.detail_tab {
            0 => self.console_tab(ui, &server.id, active),
            1 => {
                if addons_label.is_some() {
                    self.mods_tab(ui, &server);
                } else {
                    self.console_tab(ui, &server.id, active);
                }
            }
            2 => self.server_settings_tab(ui, &server),
            3 => self.properties_tab(ui, &server.id),
            _ => {}
        }
    }

    fn console_tab(&mut self, ui: &mut Ui, server_id: &str, active: bool) {
        let pal = self.palette;
        let lang = self.lang;
        let ctx = ui.ctx().clone();
        let wrap = self.config.console_word_wrap;
        let auto_scroll = self.config.console_auto_scroll;

        // The command row exists only while the server is running.
        if active {
            components::footer_bar(ui, "console_input_panel", &pal, |ui| {
                if components::button(ui, &pal, t(lang, "clear"), None, ButtonVariant::Secondary)
                    .clicked()
                {
                    self.processes.clear_console(server_id);
                }
                ui.add_space(tokens::SPACE_2);
                let send_clicked =
                    components::button(ui, &pal, t(lang, "send"), None, ButtonVariant::Primary)
                        .clicked();
                ui.add_space(tokens::SPACE_2);
                let input_w = ui.available_width();
                let resp = components::text_input(
                    ui,
                    &pal,
                    Id::unique("console_command"),
                    &mut self.console_input,
                    t(lang, "command_placeholder"),
                    input_w,
                );
                let enter = resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if send_clicked || enter {
                    self.send_console_command(&ctx, server_id);
                }
            });
        }

        let lines = self.processes.lines(server_id);
        let avail = ui.available_rect_before_wrap();
        // Output sits directly above the input row (no divider, no big gap).
        let bottom_gap = if active {
            0.0
        } else {
            tokens::SPACE_3
        };
        let outer = Rect::from_min_max(
            Pos2::new(avail.left() + tokens::PAGE_PADDING_X, avail.top() + tokens::SPACE_2),
            Pos2::new(
                avail.right() - tokens::PAGE_PADDING_X,
                avail.bottom() - bottom_gap,
            ),
        );
        let mut child =
            ui.new_child(egui::UiBuilder::new().max_rect(outer).layout(Layout::top_down(Align::Min)));
        Frame::new()
            .fill(pal.console_bg)
            .corner_radius(CornerRadius::same(tokens::RADIUS_LG))
            .inner_margin(Margin::symmetric(16, 14))
            .show(&mut child, |ui| {
                let inner_w = (outer.width() - 32.0).max(10.0);
                let inner_h = (outer.height() - 28.0).max(10.0);
                ui.set_min_size(Vec2::new(inner_w, inner_h));
                ui.set_max_width(inner_w);
                if lines.is_empty() {
                    let area = ui.available_rect_before_wrap();
                    let center = area.center();
                    icons::draw(
                        ui.painter(),
                        Rect::from_center_size(
                            Pos2::new(center.x, center.y - 26.0),
                            Vec2::splat(26.0),
                        ),
                        Icon::Terminal,
                        pal.status_gray,
                        1.6,
                    );
                    components::align_text::paint_in(
                        ui.painter(),
                        Rect::from_center_size(Pos2::new(center.x, center.y + 10.0), Vec2::new(220.0, 20.0)),
                        t(lang, "console_empty"),
                        tokens::body(),
                        pal.text_tertiary,
                        components::TextAnchor::Center,
                    );
                    ui.allocate_rect(area, Sense::hover());
                } else {
                    ScrollArea::vertical()
                        .id_salt(("console_scroll", server_id))
                        .max_height(inner_h)
                        .auto_shrink([false, false])
                        .stick_to_bottom(auto_scroll)
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            for line in &lines {
                                let color = match line.kind {
                                    LineKind::Normal => pal.console_text,
                                    LineKind::Info => pal.text_secondary,
                                    LineKind::Command => pal.accent,
                                    LineKind::Error => pal.danger,
                                    LineKind::Success => pal.success,
                                };
                                let mode = if wrap {
                                    egui::TextWrapMode::Wrap
                                } else {
                                    egui::TextWrapMode::Extend
                                };
                                let label = egui::Label::new(
                                    RichText::new(&line.text)
                                        .font(theme::mono(12.0))
                                        .color(color),
                                )
                                .wrap_mode(mode);
                                ui.add(label);
                            }
                        });
                }
            });
    }

    fn commit_rename(&mut self, ctx: &egui::Context, server_id: &str) {
        let Some((_, buf)) = self.renaming.clone() else {
            return;
        };
        let lang = self.lang;
        match server_ops::rename_server(&mut self.servers, server_id, &buf) {
            Ok(()) => {
                self.renaming = None;
                self.push_toast(ctx, ToastKind::Success, t(lang, "server_renamed"));
            }
            Err(key) => {
                self.push_toast(ctx, ToastKind::Error, t(lang, key));
            }
        }
    }
}
