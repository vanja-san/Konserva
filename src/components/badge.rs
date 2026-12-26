//! Badge / chip component for metadata labels and counters.

use gpui::{Div, FontWeight, IntoElement, SharedString, prelude::*, px};

use super::tokens;
use crate::theme::Palette;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeTone {
    Neutral,
    Accent,
    Warning,
}

impl BadgeTone {
    /// `(foreground, background)` for the tone.
    pub fn colors(self, pal: &Palette) -> (gpui::Hsla, gpui::Hsla) {
        match self {
            Self::Neutral => (pal.text_secondary, pal.control),
            Self::Accent => (pal.accent, pal.accent_soft()),
            Self::Warning => (pal.warning, pal.warning.opacity(0.14)),
        }
    }
}

pub const BADGE_HEIGHT: f32 = 18.0;
pub const BADGE_PADDING_X: f32 = 6.0;

/// Pill-shaped label.
pub fn badge(text: impl Into<SharedString>, tone: BadgeTone, pal: &Palette) -> Div {
    let (fg, bg) = tone.colors(pal);
    gpui::div()
        .h(px(BADGE_HEIGHT))
        .px(px(BADGE_PADDING_X))
        .flex()
        .items_center()
        .rounded(px(tokens::PILL_RADIUS))
        .bg(bg)
        .text_size(px(tokens::BADGE_SIZE))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .text_color(fg)
        .child(text.into())
}
