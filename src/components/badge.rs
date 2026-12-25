//! Badge / chip component for metadata labels and counters.

use egui::{Color32, CornerRadius, Pos2, Rect, Response, Sense, Ui, Vec2};

use super::align_text::{self, TextAnchor};
use super::tokens;
use crate::theme::Palette;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeTone {
    Neutral,
    Accent,
    Success,
    Warning,
    Danger,
}

impl BadgeTone {
    /// `(foreground, background)` for the tone.
    pub fn colors(self, pal: &Palette) -> (Color32, Color32) {
        match self {
            Self::Neutral => (pal.text_secondary, pal.control),
            Self::Accent => (pal.accent, pal.accent_soft()),
            Self::Success => (pal.success, pal.success.gamma_multiply(0.14)),
            Self::Warning => (pal.warning, pal.warning.gamma_multiply(0.14)),
            Self::Danger => (pal.danger, pal.danger_soft()),
        }
    }
}

pub const BADGE_HEIGHT: f32 = 20.0;
pub const BADGE_PADDING_X: f32 = 7.0;

/// Paints a badge at `left_center` and returns its width (for custom list rows).
pub fn paint_badge(
    painter: &egui::Painter,
    left_center: Pos2,
    text: &str,
    pal: &Palette,
    tone: BadgeTone,
) -> f32 {
    let (fg, bg) = tone.colors(pal);
    let w = align_text::width(painter, text, tokens::badge()) + BADGE_PADDING_X * 2.0;
    let rect = Rect::from_min_size(
        Pos2::new(left_center.x, left_center.y - BADGE_HEIGHT / 2.0),
        Vec2::new(w, BADGE_HEIGHT),
    );
    painter.rect_filled(rect, CornerRadius::same((BADGE_HEIGHT / 2.0) as u8), bg);
    align_text::paint_in(
        painter,
        rect,
        text,
        tokens::badge(),
        fg,
        TextAnchor::Center,
    );
    w
}

/// Badge laid out inside a regular `Ui` (pills in headers, tooltips, counters).
pub fn badge(ui: &mut Ui, pal: &Palette, text: &str, tone: BadgeTone) -> Response {
    let (fg, bg) = tone.colors(pal);
    let w = (align_text::width(ui.painter(), text, tokens::badge()) + BADGE_PADDING_X * 2.0).ceil();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, BADGE_HEIGHT), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same((BADGE_HEIGHT / 2.0) as u8), bg);
    align_text::paint_in(
        painter,
        rect,
        text,
        tokens::badge(),
        fg,
        TextAnchor::Center,
    );
    resp
}
