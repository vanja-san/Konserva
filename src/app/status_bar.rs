use egui::{Color32, CornerRadius, Id, Pos2, Rect, Sense, Ui, Vec2};

use super::App;
use crate::icons::{self, Icon};
use crate::i18n::t;
use crate::components::align_text;
use crate::components::tokens;
use crate::theme;

impl App {
    pub(super) fn status_bar(&mut self, ui: &mut Ui) {
        let pal = self.palette;
        let lang = self.lang;
        let ctx = ui.ctx().clone();
        let rect = ui.max_rect();
        let painter = ui.painter().clone();
        let painter_ref = &painter;
        let cy = rect.center().y;
        let font = tokens::caption();
        let total = self.servers.len();
        let running = self.processes.running_count();
        let mut x = rect.left() + tokens::PAGE_PADDING_X;
        let mut apply_update = false;

        crate::components::hairline_top(ui, rect.left(), rect.right(), rect.top(), pal.divider);

        let item = |x: &mut f32, icon: Icon, color: Color32, text: String| {
            let ir = Rect::from_center_size(Pos2::new(*x + 6.0, cy), Vec2::splat(13.0));
            icons::draw(painter_ref, ir, icon, color, 1.6);
            *x += 18.0;
            let galley = painter_ref.layout_no_wrap(text, font.clone(), pal.text_secondary);
            let w = galley.size().x;
            let top = align_text::galley_top(&galley, cy);
            painter_ref.galley(Pos2::new(*x, top), galley, pal.text_secondary);
            *x += w + 20.0;
        };

        item(&mut x, Icon::Server, pal.text_tertiary, total.to_string());
        item(
            &mut x,
            Icon::Check,
            if running > 0 { pal.success } else { pal.text_tertiary },
            running.to_string(),
        );
        item(
            &mut x,
            Icon::Clock,
            pal.text_tertiary,
            format!("{:.0}%", self.cpu_usage),
        );
        item(
            &mut x,
            Icon::Memory,
            pal.text_tertiary,
            format!("{} MB", self.used_memory_mb),
        );

        // Version on the far right.
        let version = format!("v{}", crate::model::APP_VERSION);
        let version_galley = painter.layout_no_wrap(version, font.clone(), pal.text_tertiary);
        let vx = rect.right() - tokens::PAGE_PADDING_X - version_galley.size().x;
        let version_top = align_text::galley_top(&version_galley, cy);
        painter.galley(
            Pos2::new(vx, version_top),
            version_galley,
            pal.text_tertiary,
        );
        let mut right_limit = vx - 12.0;

        // Update indicator to the left of the version.
        if let Some((percent, _)) = &self.update_applying {
            let label = format!("{} {:.0}%", t(lang, "status_update"), percent);
            let probe = painter.layout_no_wrap(label.clone(), theme::semibold(11.5), pal.accent);
            let w = probe.size().x + 22.0;
            let pill = Rect::from_min_size(
                Pos2::new(right_limit - w, cy - 10.0),
                Vec2::new(w, 20.0),
            );
            painter.rect_filled(pill, CornerRadius::same(tokens::PILL_RADIUS), pal.accent_soft());
            let galley = painter.layout_no_wrap(label, theme::semibold(11.5), pal.accent);
            let top = align_text::galley_top(&galley, cy);
            painter.galley(Pos2::new(pill.left() + 11.0, top), galley, pal.accent);
            right_limit = pill.left() - 12.0;
        } else if self.update_checking {
            let galley = painter.layout_no_wrap(
                t(lang, "status_checking").to_string(),
                font.clone(),
                pal.text_tertiary,
            );
            let w = galley.size().x;
            let top = align_text::galley_top(&galley, cy);
            painter.galley(Pos2::new(right_limit - w, top), galley, pal.text_tertiary);
            right_limit -= w + 12.0;
        } else if let Some(upd) = self.update_available.clone() {
            let label = format!("{} v{}", t(lang, "status_update"), upd.version);
            let probe = painter.layout_no_wrap(label.clone(), theme::semibold(11.5), pal.accent);
            let w = probe.size().x + 22.0;
            let pill = Rect::from_min_size(
                Pos2::new(right_limit - w, cy - 10.0),
                Vec2::new(w, 20.0),
            );
            let resp = ui.interact(pill, Id::unique("status_update_btn"), Sense::click());
            let hovered = resp.hovered();
            let (bg, fg) = if hovered {
                (pal.accent, pal.on_accent)
            } else {
                (pal.accent_soft(), pal.accent)
            };
            painter.rect_filled(pill, CornerRadius::same(tokens::PILL_RADIUS), bg);
            let galley = painter.layout_no_wrap(label, theme::semibold(11.5), fg);
            let top = align_text::galley_top(&galley, cy);
            painter.galley(Pos2::new(pill.left() + 11.0, top), galley, fg);
            if hovered {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                apply_update = true;
            }
            right_limit = pill.left() - 12.0;
        }

        let java_name = self
            .config
            .java_installations
            .iter()
            .find(|j| Some(&j.id) == self.config.default_java_id.as_ref())
            .map(|j| j.name.clone())
            .unwrap_or_else(|| "Java".to_string());
        let java_galley = painter.layout_no_wrap(java_name, font.clone(), pal.text_tertiary);
        let java_w = java_galley.size().x + 18.0;
        if x < right_limit - java_w {
            let ir = Rect::from_center_size(Pos2::new(x + 6.0, cy), Vec2::splat(13.0));
            icons::draw(&painter, ir, Icon::Java, pal.text_tertiary, 1.5);
            x += 18.0;
            let top = align_text::galley_top(&java_galley, cy);
            painter.galley(Pos2::new(x, top), java_galley, pal.text_tertiary);
        }

        if apply_update {
            self.start_update_apply(&ctx);
        }
    }
}
