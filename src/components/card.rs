//! Card surfaces: containers, hoverable list rows and icon tiles.

use egui::{Color32, CornerRadius, Frame, Margin, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2};

use super::tokens;
use crate::icons::{self, Icon};
use crate::theme::Palette;

/// Standard content container: flat surface without an outline.
pub fn card_frame(pal: &Palette) -> Frame {
    Frame::new()
        .fill(pal.card)
        .corner_radius(CornerRadius::same(tokens::RADIUS_LG))
        .inner_margin(Margin::same(tokens::CARD_PADDING_X as i8))
}

pub fn card<R>(ui: &mut Ui, pal: &Palette, add: impl FnOnce(&mut Ui) -> R) -> R {
    card_frame(pal).show(ui, add).inner
}

/// Result of allocating a hoverable list row.
pub struct ListCard {
    pub rect: Rect,
    pub response: Response,
    pub hovered: bool,
}

/// Allocates a full-width list row card with hover highlight and border accent.
pub fn list_card(ui: &mut Ui, pal: &Palette, width: f32, height: f32) -> ListCard {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    // Use the whole card rectangle: buttons inside the card steal `response.hovered()`
    // from the card, which made the highlight flicker while moving over them.
    let hovered = response.hovered() || ui.rect_contains_pointer(rect);
    ui.painter().rect(
        rect,
        CornerRadius::same(tokens::RADIUS_LG),
        if hovered { pal.card_hover } else { pal.card },
        if hovered {
            Stroke::new(1.0, pal.border)
        } else {
            Stroke::NONE
        },
        StrokeKind::Inside,
    );
    ListCard {
        rect,
        response,
        hovered,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileTone {
    Neutral,
    Accent,
    Success,
    Danger,
}

impl TileTone {
    pub fn colors(self, pal: &Palette) -> (Color32, Color32) {
        match self {
            Self::Neutral => (pal.hover, pal.text_tertiary),
            Self::Accent => (pal.accent_soft(), pal.accent),
            Self::Success => (pal.success.gamma_multiply(0.16), pal.success),
            Self::Danger => (pal.danger_soft(), pal.danger),
        }
    }
}

/// Rounded square behind an icon (list rows, empty states).
pub fn paint_tile(
    painter: &egui::Painter,
    rect: Rect,
    pal: &Palette,
    tone: TileTone,
    icon: Icon,
    icon_size: f32,
) {
    let (bg, fg) = tone.colors(pal);
    let radius = (rect.width() * 0.2).round().clamp(4.0, 10.0) as u8;
    painter.rect_filled(rect, CornerRadius::same(radius), bg);
    icons::draw(
        painter,
        Rect::from_center_size(rect.center(), Vec2::splat(icon_size)),
        icon,
        fg,
        1.7,
    );
}
