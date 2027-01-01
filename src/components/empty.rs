//! Empty-state placeholder: icon tile, title and hint, vertically centered.

use gpui::{Div, IntoElement, SharedString, div, prelude::*, px};

use super::card::{TileTone, tile};
use super::tokens;
use crate::icons::Icon;
use crate::theme::Palette;

/// Empty state filling the remaining area of a screen.
pub fn empty_state(
    pal: &Palette,
    icon: Icon,
    title: impl Into<SharedString>,
    hint: impl Into<SharedString>,
) -> Div {
    let hint = hint.into();
    div()
        .w_full()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(tokens::SPACE_3))
        .child(tile(TileTone::Neutral, icon, 48.0, 22.0, pal))
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(tokens::TITLE_DESC_GAP))
                .child(
                    div()
                        .line_height(px(tokens::LINE_BODY))
                        .text_size(px(tokens::SUBHEADING_SIZE))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(pal.text_secondary)
                        .child(title.into()),
                )
                .when(!hint.is_empty(), |d| {
                    d.child(
                        div()
                            .line_height(px(tokens::LINE_CAPTION))
                            .text_size(px(tokens::CAPTION_SIZE))
                            .text_color(pal.text_tertiary)
                            .child(hint),
                    )
                }),
        )
}
