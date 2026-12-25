//! Dropdown (select) component with a scrollable popup list.

use egui::{
    Align2, Area, Color32, CornerRadius, Frame, Id, Margin, Order, Pos2, Rect, Sense, Shadow,
    Stroke, StrokeKind, Ui, Vec2,
};

use super::align_text::{self, TextAnchor};
use super::button::ControlState;
use super::tokens;
use crate::icons::{self, Icon};
use crate::theme::Palette;

/// Index of `value` in `items`, or 0 when it is missing.
pub fn select_index<T: PartialEq>(items: &[T], value: &T) -> usize {
    items.iter().position(|x| x == value).unwrap_or(0)
}

/// Width that fits the longest item of a dropdown list.
pub fn dropdown_width(ui: &Ui, items: &[String]) -> f32 {
    let max = items
        .iter()
        .map(|s| align_text::width(ui.painter(), s, tokens::body()))
        .fold(0.0_f32, f32::max);
    (max + 40.0).clamp(88.0, 190.0).ceil()
}

/// Fluent select field: filled rounded box with a subtle border, a lighter
/// hover fill and a 2 px accent line on the bottom edge while the list is open.
fn paint_field_surface(
    painter: &egui::Painter,
    pal: &Palette,
    rect: Rect,
    hovered: bool,
    open: bool,
    enabled: bool,
) {
    let radius = CornerRadius::same(tokens::RADIUS_MD);
    let fill = if enabled && (hovered || open) {
        pal.input_bg_hover
    } else {
        pal.input_bg
    };
    let border = if !enabled {
        pal.divider
    } else if hovered || open {
        pal.border_strong
    } else {
        pal.border
    };
    painter.rect_filled(rect, radius, fill);
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    if open && enabled {
        super::input::focus_ring(painter, rect, pal);
    }
}

fn field_text_rect(rect: Rect) -> Rect {
    let text_right = rect.right() - tokens::CONTROL_PADDING_X - 14.0 - tokens::SPACE_2;
    Rect::from_min_max(
        Pos2::new(rect.left() + tokens::CONTROL_PADDING_X, rect.top()),
        Pos2::new(text_right.max(rect.left() + tokens::CONTROL_PADDING_X + 8.0), rect.bottom()),
    )
}

/// Dropdown field shown while its list is preloading: same shell, loading text
/// and a spinner in the chevron slot.
pub fn dropdown_loading(ui: &mut Ui, pal: &Palette, text: &str, width: f32) {
    let (rect, _) =
        ui.allocate_exact_size(Vec2::new(width, tokens::CONTROL_HEIGHT), Sense::hover());
    let painter = ui.painter();
    paint_field_surface(painter, pal, rect, false, false, false);
    align_text::paint_truncated_in(
        painter,
        field_text_rect(rect),
        text,
        tokens::body(),
        pal.text_secondary,
        TextAnchor::Left,
    );
    let icon_rect = Rect::from_center_size(
        Pos2::new(rect.right() - tokens::CONTROL_PADDING_X - 7.0, rect.center().y),
        Vec2::splat(14.0),
    );
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(icon_rect));
    super::feedback::spinner(&mut child, pal, 14.0);
}

/// Dropdown field. Returns the newly selected index when it changed.
pub fn dropdown(
    ui: &mut Ui,
    pal: &Palette,
    id: Id,
    current: &str,
    width: f32,
    items: &[String],
) -> Option<usize> {
    let enabled = ui.is_enabled();
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(width, tokens::CONTROL_HEIGHT), Sense::click());
    let open_id = id.with("open");
    let mut open = ui
        .ctx()
        .data_mut(|d| d.get_temp::<bool>(open_id))
        .unwrap_or(false);
    if !enabled {
        open = false;
    }
    if enabled && resp.clicked() {
        open = !open;
    }

    let painter = ui.painter();
    paint_field_surface(painter, pal, rect, resp.hovered(), open, enabled);
    align_text::paint_truncated_in(
        painter,
        field_text_rect(rect),
        current,
        tokens::body(),
        if enabled { pal.text } else { pal.text_tertiary },
        TextAnchor::Left,
    );
    icons::draw(
        painter,
        Rect::from_center_size(
            Pos2::new(
                rect.right() - tokens::CONTROL_PADDING_X - 7.0,
                rect.center().y,
            ),
            Vec2::splat(14.0),
        ),
        Icon::ChevronDown,
        if open {
            pal.accent
        } else if resp.hovered() && enabled {
            pal.text
        } else {
            pal.text_tertiary
        },
        1.7,
    );

    let mut chosen = None;
    if open {
        let popup_width = width.max(150.0);
        let screen = ui.ctx().content_rect();
        // Open upward when there is not enough room below the field, and keep
        // the popup inside the window horizontally.
        let open_up = screen.bottom() - rect.bottom() < 190.0;
        let popup_x = rect
            .left()
            .min(screen.right() - popup_width - tokens::SPACE_2)
            .max(screen.left() + tokens::SPACE_2);
        let (pivot, popup_pos) = if open_up {
            (
                Align2::LEFT_BOTTOM,
                Pos2::new(popup_x, rect.top() - tokens::SPACE_1 - 1.0),
            )
        } else {
            (
                Align2::LEFT_TOP,
                Pos2::new(popup_x, rect.bottom() + tokens::SPACE_1 + 1.0),
            )
        };
        let area = Area::new(id.with("popup"))
            .order(Order::Foreground)
            .pivot(pivot)
            .fixed_pos(popup_pos)
            .show(ui.ctx(), |ui| {
                Frame::new()
                    .fill(pal.popup_bg)
                    .stroke(Stroke::new(1.0, pal.border))
                    .corner_radius(CornerRadius::same(tokens::RADIUS_LG))
                    .shadow(Shadow {
                        offset: [0, 6],
                        blur: 20,
                        spread: 0,
                        color: Color32::from_black_alpha(if pal.is_dark { 80 } else { 30 }),
                    })
                    .inner_margin(Margin::same(tokens::POPUP_PADDING as i8))
                    .show(ui, |ui| {
                        // Subtract padding and the 1 px border on both sides, so the
                        // popup outer edges match the field outer edges exactly.
                        let list_width = popup_width - 2.0 * tokens::POPUP_PADDING - 2.0;
                        ui.set_width(list_width);
                        egui::ScrollArea::vertical()
                            .max_height(tokens::POPUP_MAX_HEIGHT)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                let mut clicked = None;
                                for (idx, item) in items.iter().enumerate() {
                                    let (r, item_resp) = ui.allocate_exact_size(
                                        Vec2::new(list_width, tokens::POPUP_ITEM_HEIGHT),
                                        Sense::click(),
                                    );
                                    let selected = item == current;
                                    let bg = if item_resp.hovered() {
                                        Some(pal.hover)
                                    } else if selected {
                                        Some(pal.selected)
                                    } else {
                                        None
                                    };
                                    if let Some(bg) = bg {
                                        ui.painter().rect_filled(
                                            r,
                                            CornerRadius::same(tokens::RADIUS_SM),
                                            bg,
                                        );
                                    }
                                    // Text inset: popup padding + item padding = field text padding.
                                    let text_rect = r.shrink2(Vec2::new(
                                        tokens::POPUP_ITEM_PADDING_X,
                                        0.0,
                                    ));
                                    align_text::paint_truncated_in(
                                        ui.painter(),
                                        text_rect,
                                        item,
                                        if selected {
                                            tokens::body_strong()
                                        } else {
                                            tokens::body()
                                        },
                                        if selected { pal.accent } else { pal.text },
                                        TextAnchor::Left,
                                    );
                                    if item_resp.clicked() {
                                        clicked = Some(idx);
                                    }
                                }
                                clicked
                            })
                            .inner
                    })
                    .inner
            });

        if let Some(idx) = area.inner {
            chosen = Some(idx);
            open = false;
        } else if ui.input(|i| i.pointer.any_click()) {
            let pointer = ui.input(|i| i.pointer.interact_pos());
            let inside_popup = pointer
                .map(|p| area.response.rect.contains(p))
                .unwrap_or(false);
            let inside_button = pointer.map(|p| rect.contains(p)).unwrap_or(false);
            if !inside_popup && !inside_button {
                open = false;
            }
        }
    }
    ui.ctx().data_mut(|d| d.insert_temp(open_id, open));
    if resp.hovered() && enabled {
        let _ = ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    chosen
}
