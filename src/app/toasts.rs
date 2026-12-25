use egui::{
    Align, Align2, Color32, CornerRadius, Frame, Id, Layout, Margin, Order, RichText, Sense,
    Shadow, Vec2,
};

use super::{App, ToastKind};
use crate::icons::{self, Icon};
use crate::components::tokens;

impl App {
    pub(super) fn toasts(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        self.toasts.retain(|t| now - t.created < 4.5);
        if self.toasts.is_empty() {
            return;
        }
        let pal = self.palette;
        let toasts = self.toasts.clone();
        egui::Area::new(Id::unique("konserva_toasts"))
            .order(Order::Foreground)
            .anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -46.0))
            .interactable(false)
            .show(ctx, |ui| {
                ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.y = tokens::SPACE_2;
                    for toast in toasts.iter().rev() {
                        Frame::new()
                            .fill(pal.popup_bg)
                            .corner_radius(CornerRadius::same(tokens::RADIUS_LG))
                            .shadow(Shadow {
                                offset: [0, 6],
                                blur: 20,
                                spread: 0,
                                color: Color32::from_black_alpha(if pal.is_dark { 100 } else { 36 }),
                            })
                            .inner_margin(Margin::symmetric(14, 10))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let (icon, color) = match toast.kind {
                                        ToastKind::Success => (Icon::Check, pal.success),
                                        ToastKind::Error => (Icon::Warning, pal.danger),
                                        ToastKind::Warning => (Icon::Warning, pal.warning),
                                        ToastKind::Info => (Icon::Info, pal.accent),
                                    };
                                    let (ir, _) =
                                        ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                                    icons::draw(ui.painter(), ir, icon, color, 1.8);
                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new(&toast.text)
                                            .font(tokens::body())
                                            .color(pal.text),
                                    );
                                });
                            });
                    }
                });
            });
    }
}
