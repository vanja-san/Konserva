//! Card surfaces: icon tiles and small visual helpers for list rows.

use gpui::{Div, IntoElement, prelude::*, px};

use super::tokens;
use crate::icons::{self, Icon};
use crate::theme::Palette;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileTone {
    Neutral,
}

impl TileTone {
    pub fn colors(self, pal: &Palette) -> (gpui::Hsla, gpui::Hsla) {
        match self {
            Self::Neutral => (pal.hover, pal.text_tertiary),
        }
    }
}

/// Rounded square behind an icon (list rows, empty states).
pub fn tile(tone: TileTone, icon: Icon, size: f32, icon_size: f32, pal: &Palette) -> Div {
    let (bg, fg) = tone.colors(pal);
    let radius = if size >= 48.0 {
        tokens::RADIUS_LG + 2.0
    } else {
        tokens::TILE_RADIUS
    };
    gpui::div()
        .size(px(size))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(radius))
        .bg(bg)
        .child(icons::icon(icon, icon_size, fg, 1.7).into_any_element())
}
