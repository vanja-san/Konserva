//! Text input components (single-line and multiline).
//!
//! Fluent controls: filled rounded fields with a subtle border at rest,
//! a slightly lighter fill on hover and a 2 px accent line on the bottom edge
//! while focused. All inputs have exactly `CONTROL_HEIGHT` (single-line) and
//! keep `CONTROL_PADDING_X` between the border and the text.

use egui::{
    Align, Align2, Color32, CornerRadius, Frame, Id, Layout, Margin, Pos2, Rect, Response,
    RichText, Sense, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, Vec2,
};

use super::tokens;
use crate::theme::Palette;

/// Focus indicator: a clean rounded accent outline with a soft outer glow.
/// Used for focused fields and open selects; it follows the control's own
/// corners, so there are no clipped or sharp edges.
pub fn focus_ring(painter: &egui::Painter, rect: Rect, pal: &Palette) {
    let radius = CornerRadius::same(tokens::RADIUS_MD);
    let glow = Color32::from_rgba_unmultiplied(
        pal.accent.r(),
        pal.accent.g(),
        pal.accent.b(),
        if pal.is_dark { 52 } else { 40 },
    );
    painter.rect_stroke(
        rect.expand(2.0),
        CornerRadius::same(tokens::RADIUS_MD + 2),
        Stroke::new(2.0, glow),
        StrokeKind::Middle,
    );
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(1.5, pal.accent),
        StrokeKind::Inside,
    );
}

/// Single-line text field with focus, hover and disabled states.
pub fn text_input(
    ui: &mut Ui,
    pal: &Palette,
    id: Id,
    value: &mut String,
    hint: &str,
    width: f32,
) -> Response {
    let enabled = ui.is_enabled();
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(width.max(tokens::CONTROL_HEIGHT), tokens::CONTROL_HEIGHT),
        Sense::hover(),
    );
    let inner_rect = Rect::from_min_max(
        Pos2::new(rect.left() + tokens::CONTROL_PADDING_X, rect.top() + 1.0),
        Pos2::new(rect.right() - tokens::CONTROL_PADDING_X, rect.bottom() - 1.0),
    );
    let radius = CornerRadius::same(tokens::RADIUS_MD);
    // Field surface first, so the text edit draws on top of it. State is read
    // from memory and pointer position here, before the text edit exists.
    let focused_now = ui.memory(|m| m.has_focus(id));
    let hovered_now = enabled && ui.rect_contains_pointer(rect);
    let fill = if enabled && hovered_now && !focused_now {
        pal.input_bg_hover
    } else {
        pal.input_bg
    };
    ui.painter().rect_filled(rect, radius, fill);
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(inner_rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    let resp = child.add_enabled(
        enabled,
        TextEdit::singleline(value)
            .id(id)
            .frame(Frame::NONE)
            .hint_text(RichText::new(hint).color(pal.text_tertiary))
            .text_color(if enabled { pal.text } else { pal.text_tertiary })
            .font(tokens::body())
            .desired_width(inner_rect.width())
            .min_size(inner_rect.size())
            .align(Align2::LEFT_CENTER),
    );

    // Clicking the field padding also focuses the text edit.
    let hit = ui.interact(rect, id.with("field"), Sense::click());
    if enabled && hit.clicked() {
        ui.memory_mut(|m| m.request_focus(id));
    }

    let focused = resp.has_focus();
    let hovered = enabled && (hit.hovered() || resp.hovered() || hovered_now);
    let border = if focused || hovered {
        pal.border_strong
    } else {
        pal.border
    };
    ui.painter()
        .rect_stroke(rect, radius, Stroke::new(1.0, border), StrokeKind::Inside);
    if focused {
        focus_ring(ui.painter(), rect, pal);
    }
    resp
}

/// Multiline field (for example JVM arguments).
pub fn multiline_input(
    ui: &mut Ui,
    pal: &Palette,
    id: Id,
    value: &mut String,
    rows: usize,
) -> Response {
    let enabled = ui.is_enabled();
    let radius = CornerRadius::same(tokens::RADIUS_MD);
    let frame = Frame::new()
        .fill(pal.input_bg)
        .corner_radius(radius)
        .inner_margin(Margin::symmetric(
            tokens::CONTROL_PADDING_X as i8,
            tokens::SPACE_2 as i8,
        ));
    let inner = frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.add_enabled(
            enabled,
            TextEdit::multiline(value)
                .id(id)
                .frame(Frame::NONE)
                .font(tokens::mono(12.0))
                .text_color(if enabled { pal.text } else { pal.text_tertiary })
                .desired_rows(rows)
                .desired_width(f32::INFINITY),
        )
    });
    let rect = inner.response.rect;
    let hovered = enabled && inner.response.hovered();
    let border = if inner.inner.has_focus() || hovered {
        pal.border_strong
    } else {
        pal.border
    };
    ui.painter()
        .rect_stroke(rect, radius, Stroke::new(1.0, border), StrokeKind::Inside);
    if inner.inner.has_focus() {
        focus_ring(ui.painter(), rect, pal);
    }
    inner.inner
}
