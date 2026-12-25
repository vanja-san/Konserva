//! Empty-state placeholder: icon tile, title and hint, vertically centered.

use egui::{Pos2, Rect, Sense, Ui, Vec2};

use super::align_text::{self, TextAnchor};
use super::card::{paint_tile, TileTone};
use super::tokens;
use crate::icons::Icon;
use crate::theme::Palette;

/// Paints an empty state across the remaining area of `ui`.
pub fn empty_state(ui: &mut Ui, pal: &Palette, icon: Icon, title: &str, hint: &str) {
    let rect = ui.available_rect_before_wrap();
    let center = rect.center();
    let tile = Rect::from_center_size(Pos2::new(center.x, center.y - 44.0), Vec2::splat(56.0));
    paint_tile(ui.painter(), tile, pal, TileTone::Neutral, icon, 26.0);
    let row_w = (rect.width() - 2.0 * tokens::PAGE_PADDING_X).max(120.0);
    let title_rect = Rect::from_center_size(
        Pos2::new(center.x, center.y + 4.0),
        Vec2::new(row_w, 22.0),
    );
    align_text::paint_truncated_in(
        ui.painter(),
        title_rect,
        title,
        tokens::subheading(),
        pal.text_secondary,
        TextAnchor::Center,
    );
    if !hint.is_empty() {
        let hint_rect = Rect::from_center_size(
            Pos2::new(center.x, center.y + 26.0),
            Vec2::new(row_w, 20.0),
        );
        align_text::paint_truncated_in(
            ui.painter(),
            hint_rect,
            hint,
            tokens::caption(),
            pal.text_tertiary,
            TextAnchor::Center,
        );
    }
    ui.allocate_rect(rect, Sense::hover());
}
