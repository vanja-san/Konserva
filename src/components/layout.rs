//! Layout patterns shared by all screens: page columns, sections,
//! setting rows, footers and pixel-crisp hairlines.

use egui::{Align, Color32, CornerRadius, Frame, Layout, Margin, Pos2, Rect, RichText, Stroke, Ui};

use super::tokens;
use crate::theme::Palette;

/// Standard screen column: horizontal page padding on both sides.
/// The closure receives a vertical `Ui` whose width is the content width.
/// Vertical item spacing is off, so every gap is set explicitly.
pub fn page<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        ui.add_space(tokens::PAGE_PADDING_X);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.set_width((ui.available_width() - tokens::PAGE_PADDING_X).max(120.0));
            add(ui)
        })
        .inner
    })
    .inner
}

/// Horizontal hairline exactly one physical pixel high, snapped to the device
/// pixel grid. The line occupies `[top, top + 1px]`.
pub fn hairline_top(ui: &Ui, left: f32, right: f32, top: f32, color: Color32) {
    let pp = ui.ctx().pixels_per_point();
    let y = (top * pp).round();
    ui.painter().rect_filled(
        Rect::from_min_max(
            Pos2::new(left, y / pp),
            Pos2::new(right, (y + 1.0) / pp),
        ),
        CornerRadius::ZERO,
        color,
    );
}

/// Horizontal hairline exactly one physical pixel high whose bottom edge sits
/// at `bottom`. The line occupies `[bottom - 1px, bottom]`.
pub fn hairline_bottom(ui: &Ui, left: f32, right: f32, bottom: f32, color: Color32) {
    let pp = ui.ctx().pixels_per_point();
    let y = (bottom * pp).round();
    ui.painter().rect_filled(
        Rect::from_min_max(
            Pos2::new(left, (y - 1.0) / pp),
            Pos2::new(right, y / pp),
        ),
        CornerRadius::ZERO,
        color,
    );
}

/// True while the cursor still sits at the top of the current container.
fn at_content_top(ui: &Ui) -> bool {
    ui.cursor().top() <= ui.max_rect().top() + 0.5
}

/// Separator between rows of a card: a crisp hairline spanning the full card
/// width. It is skipped for the first row, so a card never ends with a
/// dangling line above its bottom border. Rows own their vertical padding,
/// so separators only sit between two rows.
fn row_separator(ui: &mut Ui, pal: &Palette) {
    if at_content_top(ui) {
        return;
    }
    let rect = ui.available_rect_before_wrap();
    let pp = ui.ctx().pixels_per_point();
    hairline_top(ui, rect.left(), rect.right(), rect.top(), pal.divider);
    ui.add_space(1.0 / pp);
}

/// Small group heading placed above a card. It is inset to the same
/// x coordinate as the text inside the card.
pub fn group_title(ui: &mut Ui, pal: &Palette, title: &str) {
    ui.horizontal(|ui| {
        ui.add_space(tokens::CARD_TEXT_INSET);
        ui.label(
            RichText::new(title)
                .font(tokens::overline())
                .color(pal.text_secondary),
        );
    });
    ui.add_space(8.0);
}

/// Section: group heading + flat card with compact rows inside.
pub fn section(ui: &mut Ui, pal: &Palette, title: &str, add: impl FnOnce(&mut Ui)) {
    group_title(ui, pal, title);
    Frame::new()
        .fill(pal.card)
        .corner_radius(CornerRadius::same(tokens::RADIUS_LG))
        .inner_margin(Margin::same(0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
    ui.add_space(tokens::SPACE_5);
}

/// Row of a section card: title + description on the left, control on the right.
/// Text and control keep the card padding on both sides, so all rows share the
/// same left and right edges. A hairline separates it from the row above.
pub fn setting_row(
    ui: &mut Ui,
    pal: &Palette,
    title: &str,
    desc: &str,
    add_control: impl FnOnce(&mut Ui),
) {
    row_separator(ui, pal);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::CARD_PADDING_X;
        ui.add_space(tokens::CARD_PADDING_X);
        ui.vertical(|ui| {
            ui.set_width((ui.available_width() - tokens::CONTROL_COLUMN_MIN).max(110.0));
            ui.add_space(tokens::ROW_PADDING_Y);
            ui.label(RichText::new(title).font(tokens::body()).color(pal.text));
            if !desc.is_empty() {
                ui.add_space(1.0);
                ui.label(
                    RichText::new(desc)
                        .font(tokens::caption())
                        .color(pal.text_tertiary),
                );
            }
            ui.add_space(tokens::ROW_PADDING_Y);
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_space(tokens::CARD_PADDING_X);
            add_control(ui);
        });
    });
}

/// Full-width row inside a section card with the standard card padding:
/// used for blocks (text areas, action buttons, custom rows) that are not
/// label + control rows. A hairline separates it from the row above.
pub fn card_row<R>(ui: &mut Ui, pal: &Palette, add: impl FnOnce(&mut Ui) -> R) -> R {
    row_separator(ui, pal);
    ui.horizontal(|ui| {
        ui.add_space(tokens::CARD_PADDING_X);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.set_width((ui.available_width() - tokens::CARD_PADDING_X).max(120.0));
            ui.add_space(tokens::ROW_PADDING_Y);
            let out = add(ui);
            ui.add_space(tokens::ROW_PADDING_Y);
            out
        })
        .inner
    })
    .inner
}

/// Action row inside a section card: one control aligned to the right edge
/// of the card padding. A hairline separates it from the row above.
pub fn action_row(ui: &mut Ui, pal: &Palette, add_control: impl FnOnce(&mut Ui)) {
    row_separator(ui, pal);
    ui.horizontal(|ui| {
        ui.add_space(tokens::CARD_PADDING_X);
        ui.vertical(|ui| {
            ui.set_width((ui.available_width() - tokens::CARD_PADDING_X).max(120.0));
            ui.add_space(tokens::ROW_PADDING_Y);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(tokens::CARD_PADDING_X);
                add_control(ui);
            });
            ui.add_space(tokens::ROW_PADDING_Y);
        });
    });
}

/// Bottom action bar with a fixed height and the standard paddings.
pub fn footer_bar<R>(ui: &mut Ui, id: &str, pal: &Palette, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Panel::bottom(id)
        .exact_size(tokens::FOOTER_HEIGHT)
        .resizable(false)
        .frame(
            Frame::new()
                .fill(pal.bg)
                .inner_margin(Margin::symmetric(
                    tokens::PAGE_PADDING_X as i8,
                    ((tokens::FOOTER_HEIGHT - tokens::CONTROL_HEIGHT) / 2.0) as i8,
                )),
        )
        .show(ui, |ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| add(ui))
                .inner
        })
        .inner
}

/// Secondary muted line used under cards and metadata rows.
pub fn muted(ui: &mut Ui, pal: &Palette, text: &str) {
    ui.label(
        RichText::new(text)
            .font(tokens::caption())
            .color(pal.text_tertiary),
    );
}
