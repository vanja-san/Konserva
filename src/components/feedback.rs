//! Feedback components: spinner, progress bar and the confirmation dialog.

use egui::{
    Align, Color32, Context, CornerRadius, Frame, Id, Layout, Margin, RichText, Sense, Shadow,
    Stroke, Ui, Vec2,
};

use super::button::{button, ButtonVariant};
use super::tokens;
use crate::theme::Palette;

/// Rotating arc; requests repaints only while visible.
pub fn spinner(ui: &mut Ui, pal: &Palette, size: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let time = ui.input(|i| i.time);
    let center = rect.center();
    let radius = size * 0.38;
    let start = (time * 4.0) as f32;
    let segments = 20;
    let pts: Vec<egui::Pos2> = (0..=segments)
        .map(|i| {
            let a = start + i as f32 * (std::f32::consts::TAU * 0.75) / segments as f32;
            let (s, c) = a.sin_cos();
            egui::Pos2::new(center.x + c * radius, center.y + s * radius)
        })
        .collect();
    ui.painter()
        .add(egui::Shape::line(pts, Stroke::new(2.0, pal.accent)));
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(16));
    resp
}

/// Thin rounded progress bar.
pub fn progress_bar(ui: &mut Ui, pal: &Palette, fraction: f32, width: f32) {
    let fraction = fraction.clamp(0.0, 1.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 6.0), Sense::hover());
    let radius = CornerRadius::same(3);
    ui.painter().rect_filled(rect, radius, pal.border);
    if fraction > 0.0 {
        let fill = egui::Rect::from_min_size(
            rect.min,
            Vec2::new((rect.width() * fraction).max(4.0), rect.height()),
        );
        ui.painter().rect_filled(fill, radius, pal.accent);
    }
}

/// Dimmed backdrop + centered confirmation dialog.
/// Returns `Some(true)` on confirm, `Some(false)` on cancel, `None` while open.
pub fn confirm_dialog(
    ctx: &Context,
    pal: &Palette,
    title: &str,
    message: &str,
    confirm_label: &str,
    cancel_label: &str,
    danger: bool,
) -> Option<bool> {
    let mut result = None;
    egui::Modal::new(Id::unique("konserva_confirm_modal"))
        .backdrop_color(pal.overlay)
        .frame(
            Frame::new()
                .fill(pal.card)
                .stroke(Stroke::new(1.0, pal.border))
                .corner_radius(CornerRadius::same(tokens::RADIUS_XL))
                .shadow(Shadow {
                    offset: [0, 12],
                    blur: 36,
                    spread: 0,
                    color: Color32::from_black_alpha(if pal.is_dark { 120 } else { 46 }),
                })
                .inner_margin(Margin::same(24)),
        )
        .show(ctx, |ui| {
            ui.set_width(tokens::DIALOG_WIDTH);
            ui.label(
                RichText::new(title)
                    .font(tokens::heading())
                    .color(pal.text),
            );
            ui.add_space(tokens::SPACE_2);
            ui.label(
                RichText::new(message)
                    .font(tokens::body())
                    .color(pal.text_secondary),
            );
            ui.add_space(18.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if button(
                    ui,
                    pal,
                    confirm_label,
                    None,
                    if danger {
                        ButtonVariant::Danger
                    } else {
                        ButtonVariant::Primary
                    },
                )
                .clicked()
                {
                    result = Some(true);
                }
                ui.add_space(tokens::SPACE_2);
                if button(ui, pal, cancel_label, None, ButtonVariant::Secondary).clicked() {
                    result = Some(false);
                }
            });
        });
    result
}
