use egui::{CornerRadius, Color32, Id, Pos2, Rect, Sense, Ui, Vec2, ViewportCommand};

use super::App;
use super::Screen;
use crate::i18n::t;
use crate::icons::{self, Icon};
use crate::components::tokens;
use crate::theme;

impl App {
    pub(super) fn title_bar(&mut self, ui: &mut Ui) {
        let pal = self.palette;
        let rect = ui.max_rect();
        let cy = rect.center().y;

        let drag = ui.interact(
            rect,
            Id::unique("konserva_title_drag"),
            Sense::click_and_drag(),
        );
        if drag.drag_started() {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if drag.double_clicked() {
            let is_max = ui.input(|i| i.viewport().maximized.unwrap_or(false));
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::Maximized(!is_max));
        }

        crate::components::hairline_bottom(ui, rect.left(), rect.right(), rect.bottom(), pal.divider);

        let btn_w = 44.0;
        let mut x = rect.left() + tokens::PAGE_PADDING_X;
        if self.screen != Screen::Servers {
            // Back is a caption-style cell, like the system buttons and the gear.
            let back_rect = Rect::from_min_max(
                Pos2::new(rect.left(), rect.top()),
                Pos2::new(rect.left() + btn_w, rect.bottom()),
            );
            let resp = ui.interact(back_rect, Id::unique("title_back"), Sense::click());
            let hovered = resp.hovered();
            let pressed = resp.is_pointer_button_down_on();
            if hovered || pressed {
                let bg = if pressed {
                    if pal.is_dark {
                        Color32::from_white_alpha(10)
                    } else {
                        Color32::from_black_alpha(12)
                    }
                } else if pal.is_dark {
                    Color32::from_white_alpha(16)
                } else {
                    Color32::from_black_alpha(18)
                };
                ui.painter().rect_filled(back_rect, CornerRadius::ZERO, bg);
            }
            icons::draw(
                ui.painter(),
                Rect::from_center_size(back_rect.center(), Vec2::splat(tokens::ICON_SIZE)),
                Icon::Back,
                pal.text,
                1.8,
            );
            if resp.clicked() {
                self.screen = Screen::Servers;
            }
            x = rect.left() + btn_w + tokens::SPACE_3;
        }

        // Quiet brand mark: accent glyph without a filled tile.
        let logo = Rect::from_center_size(Pos2::new(x + 9.0, cy), Vec2::splat(16.0));
        icons::draw(ui.painter(), logo, Icon::Cube, pal.accent, 1.9);
        x += 25.0;

        let title = t(self.lang, "app_title");
        let title_galley =
            ui.painter()
                .layout_no_wrap(title.to_string(), theme::semibold(13.0), pal.text);
        let title_top = crate::components::align_text::galley_top(&title_galley, cy);
        ui.painter()
            .galley(Pos2::new(x, title_top), title_galley, pal.text);

        // Window controls.
        let mut rx = rect.right();
        let close_rect =
            Rect::from_min_max(Pos2::new(rx - btn_w, rect.top()), Pos2::new(rx, rect.bottom()));
        rx -= btn_w;
        let max_rect =
            Rect::from_min_max(Pos2::new(rx - btn_w, rect.top()), Pos2::new(rx, rect.bottom()));
        rx -= btn_w;
        let min_rect =
            Rect::from_min_max(Pos2::new(rx - btn_w, rect.top()), Pos2::new(rx, rect.bottom()));
        rx -= btn_w;

        // The settings button is a caption-style cell next to the window buttons.
        let gear_rect =
            Rect::from_min_max(Pos2::new(rx - btn_w, rect.top()), Pos2::new(rx, rect.bottom()));

        let min_resp = ui.interact(min_rect, Id::unique("title_min"), Sense::click());
        let max_resp = ui.interact(max_rect, Id::unique("title_max"), Sense::click());
        let close_resp = ui.interact(close_rect, Id::unique("title_close"), Sense::click());
        let gear_resp = ui.interact(gear_rect, Id::unique("title_gear"), Sense::click());

        // Windows 11 caption buttons: flat full-height cells, no rounding.
        // Hover: subtle white/black tint on min/max, system red on close.
        let paint_win_btn = |painter: &egui::Painter,
                             r: Rect,
                             icon: Icon,
                             hovered: bool,
                             pressed: bool,
                             close: bool| {
            if hovered || pressed {
                let bg = if close {
                    if pressed {
                        Color32::from_rgb(0xB0, 0x27, 0x1B)
                    } else {
                        Color32::from_rgb(0xC4, 0x2B, 0x1C)
                    }
                } else if pal.is_dark {
                    Color32::from_white_alpha(if pressed { 10 } else { 16 })
                } else {
                    Color32::from_black_alpha(if pressed { 12 } else { 18 })
                };
                painter.rect_filled(r, CornerRadius::ZERO, bg);
            }
            let color = if close && (hovered || pressed) {
                Color32::WHITE
            } else {
                pal.text
            };
            icons::draw(
                painter,
                Rect::from_center_size(r.center(), Vec2::splat(10.0)),
                icon,
                color,
                1.0,
            );
        };

        paint_win_btn(
            ui.painter(),
            min_rect,
            Icon::WindowMin,
            min_resp.hovered(),
            min_resp.is_pointer_button_down_on(),
            false,
        );
        paint_win_btn(
            ui.painter(),
            max_rect,
            Icon::WindowMax,
            max_resp.hovered(),
            max_resp.is_pointer_button_down_on(),
            false,
        );
        paint_win_btn(
            ui.painter(),
            close_rect,
            Icon::WindowClose,
            close_resp.hovered(),
            close_resp.is_pointer_button_down_on(),
            true,
        );

        let gear_hovered = gear_resp.hovered();
        let gear_pressed = gear_resp.is_pointer_button_down_on();
        let gear_active = self.screen == Screen::Settings;
        if gear_hovered || gear_pressed || gear_active {
            let bg = if gear_pressed {
                if pal.is_dark {
                    Color32::from_white_alpha(10)
                } else {
                    Color32::from_black_alpha(12)
                }
            } else if gear_active && !gear_hovered {
                pal.accent_soft()
            } else if pal.is_dark {
                Color32::from_white_alpha(16)
            } else {
                Color32::from_black_alpha(18)
            };
            ui.painter()
                .rect_filled(gear_rect, CornerRadius::ZERO, bg);
        }
        icons::draw(
            ui.painter(),
            Rect::from_center_size(gear_rect.center(), Vec2::splat(tokens::ICON_SIZE)),
            Icon::Gear,
            if gear_active {
                pal.accent
            } else {
                pal.text
            },
            1.7,
        );

        if min_resp.clicked() {
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::Minimized(true));
        }
        if max_resp.clicked() {
            let is_max = ui.input(|i| i.viewport().maximized.unwrap_or(false));
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::Maximized(!is_max));
        }
        if close_resp.clicked() {
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
        }
        if gear_resp.clicked() {
            self.screen = if self.screen == Screen::Settings {
                Screen::Servers
            } else {
                Screen::Settings
            };
        }
    }
}
