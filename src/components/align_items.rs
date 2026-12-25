//! Item alignment and spacing helpers: rows, columns and trailing groups.
//!
//! Grid rules used by every screen:
//! - screen content uses `layout::page`: edges sit `PAGE_PADDING_X` from the window;
//! - list rows keep `LIST_PADDING_X` inside their border on both sides;
//! - section cards keep `CARD_PADDING_X` inside their border on both sides;
//! - image tiles, text blocks and action buttons start from those insets,
//!   never from ad-hoc numbers.

use egui::{Align, Layout, Ui, Vec2};

use super::tokens;

/// Horizontal row with a fixed gap; children are centered vertically.
pub fn row<R>(ui: &mut Ui, gap: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        add(ui)
    })
    .inner
}

/// Vertical column with a fixed gap.
pub fn column<R>(ui: &mut Ui, gap: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = gap;
        add(ui)
    })
    .inner
}

/// Group placed against the right edge of the current row.
/// Items are added from right to left: the first widget is the right-most one.
pub fn trailing<R>(ui: &mut Ui, gap: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = gap;
        add(ui)
    })
    .inner
}

/// Row with a leading group on the left and a trailing group on the right edge.
/// The trailing closure adds items from right to left (see `trailing`).
pub fn row_split<R>(
    ui: &mut Ui,
    gap: f32,
    leading: impl FnOnce(&mut Ui),
    trailing_add: impl FnOnce(&mut Ui) -> R,
) -> R {
    row(ui, gap, |ui| {
        leading(ui);
        trailing(ui, gap, trailing_add)
    })
}

/// Vertical center: a box of full width and `height` whose content is
/// centered vertically.
pub fn centered_row<R>(ui: &mut Ui, height: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.allocate_ui_with_layout(
        Vec2::new(ui.available_width(), height),
        Layout::left_to_right(Align::Center),
        add,
    )
    .inner
}

/// Leading page inset: content starts at the standard page edge.
pub fn page_inset(ui: &mut Ui) {
    ui.add_space(tokens::PAGE_PADDING_X);
}

/// Width of the content column when `ui` is a full-width row:
/// the page edge on both sides is removed.
pub fn content_width(ui: &Ui) -> f32 {
    (ui.available_width() - tokens::PAGE_PADDING_X).max(120.0)
}

/// Trailing page inset for a right-to-left row.
pub fn page_inset_end(ui: &mut Ui) {
    ui.add_space(tokens::PAGE_PADDING_X);
}

/// Width left for the label column of a setting row.
pub fn label_column_width(ui: &Ui) -> f32 {
    (ui.available_width() - tokens::CONTROL_COLUMN_MIN).max(110.0)
}

/// Left inset of list row content (inside the row border).
pub fn list_inset(ui: &mut Ui) {
    ui.add_space(tokens::LIST_PADDING_X);
}

/// Left inset of section card content (inside the card border).
pub fn card_inset(ui: &mut Ui) {
    ui.add_space(tokens::CARD_PADDING_X);
}

/// Right inset for a right-to-left row: adds the padding that is missing
/// after the last item so the item edge sits `px` from the row edge.
pub fn end_inset(ui: &mut Ui, px: f32) {
    let rest = px - ui.spacing().item_spacing.x;
    ui.add_space(rest.max(0.0));
}
