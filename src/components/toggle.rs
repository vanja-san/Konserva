//! Switch (toggle) component with an animated knob.

use egui::{Color32, CornerRadius, Id, Pos2, Rect, Response, Sense, Ui, Vec2};

use super::button::ControlState;
use crate::theme::Palette;

pub const TOGGLE_WIDTH: f32 = 36.0;
pub const TOGGLE_HEIGHT: f32 = 20.0;

fn track_color(pal: &Palette, value: bool, state: ControlState) -> Color32 {
    match (value, state) {
        (true, ControlState::Hover) => pal.accent_hover,
        (true, ControlState::Pressed) => pal.accent_pressed,
        (true, _) => pal.accent,
        (false, ControlState::Hover) => pal.hover,
        (false, ControlState::Pressed) => pal.pressed,
        (false, _) => pal.control,
    }
}

fn knob_color(pal: &Palette, value: bool) -> Color32 {
    if value {
        pal.on_accent
    } else {
        pal.text_secondary
    }
}

fn paint_track(painter: &egui::Painter, rect: Rect, pal: &Palette, bg: Color32, value: bool) {
    let radius = CornerRadius::same((rect.height() / 2.0) as u8);
    painter.rect_filled(rect, radius, bg);
    if !value {
        painter.rect_stroke(
            rect,
            radius,
            egui::Stroke::new(1.0, pal.border_strong),
            egui::StrokeKind::Inside,
        );
    }
}

/// Animated switch. Marks the response as changed when toggled.
pub fn toggle(ui: &mut Ui, pal: &Palette, value: &mut bool) -> Response {
    let (rect, mut resp) =
        ui.allocate_exact_size(Vec2::new(TOGGLE_WIDTH, TOGGLE_HEIGHT), Sense::click());
    let target = if *value { 1.0 } else { 0.0 };
    let anim_id = resp.id.with("toggle_anim");
    let current = ui
        .ctx()
        .data_mut(|d| d.get_temp::<f32>(anim_id))
        .unwrap_or(target);
    let dt = ui.input(|i| i.stable_dt).clamp(0.0, 0.1);
    let next = current + (target - current) * (dt * 18.0).min(1.0);
    let pos = if (next - target).abs() < 0.001 {
        target
    } else {
        next
    };
    ui.ctx().data_mut(|d| d.insert_temp(anim_id, pos));
    if (pos - target).abs() >= 0.001 {
        ui.ctx().request_repaint();
    }

    let state = ControlState::resolve(
        ui.is_enabled(),
        resp.hovered(),
        resp.is_pointer_button_down_on(),
    );
    let bg = track_color(pal, *value, state);
    paint_track(ui.painter(), rect, pal, bg, *value);
    let knob_x = rect.left() + 10.0 + (rect.width() - 20.0) * pos;
    ui.painter()
        .circle_filled(Pos2::new(knob_x, rect.center().y), 7.5, knob_color(pal, *value));

    if resp.clicked() {
        *value = !*value;
        resp.mark_changed();
    }
    resp
}

/// Switch drawn at a fixed rectangle (for custom list rows). Returns true on click.
pub fn toggle_painted(ui: &mut Ui, pal: &Palette, rect: Rect, value: bool, id: Id) -> bool {
    let resp = ui.interact(rect, id, Sense::click());
    let state = ControlState::resolve(true, resp.hovered(), resp.is_pointer_button_down_on());
    let bg = track_color(pal, value, state);
    paint_track(ui.painter(), rect, pal, bg, value);
    let knob_x = if value {
        rect.right() - rect.height() / 2.0
    } else {
        rect.left() + rect.height() / 2.0
    };
    ui.painter().circle_filled(
        Pos2::new(knob_x, rect.center().y),
        (rect.height() / 2.0 - 2.0).max(1.0),
        knob_color(pal, value),
    );
    if resp.hovered() {
        let _ = ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}
