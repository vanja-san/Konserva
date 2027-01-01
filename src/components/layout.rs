//! Layout patterns shared by all screens: page columns, sections,
//! setting rows, footers and hairlines.

use gpui::{AnyElement, Div, FontWeight, Hsla, IntoElement, SharedString, div, prelude::*, px};

use super::tokens;
use crate::theme::Palette;

/// Section heading used inside panel headers.
pub fn group_title(pal: &Palette, title: impl Into<SharedString>) -> Div {
    div()
        .min_w(px(0.0))
        .line_height(px(tokens::LINE_HEADING))
        .text_size(px(tokens::HEADING_SIZE))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(pal.text)
        .child(title.into())
}

/// Section: one panel with a header and rows, matching the console/mods panels.
pub fn section(pal: &Palette, title: impl Into<SharedString>, rows: Vec<AnyElement>) -> Div {
    section_with_status(pal, title, None, rows)
}

/// Section with an optional right-aligned status label in its header.
pub fn section_with_status(
    pal: &Palette,
    title: impl Into<SharedString>,
    status: Option<(SharedString, Hsla)>,
    rows: Vec<AnyElement>,
) -> Div {
    let mut heading = div()
        .w_full()
        .px(px(tokens::CARD_PADDING_X))
        .py(px(tokens::SPACE_2))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(tokens::SPACE_2))
        .border_b_1()
        .border_color(pal.divider)
        .child(group_title(pal, title));
    if let Some((text, color)) = status {
        heading = heading.child(
            div()
                .flex_none()
                .line_height(px(tokens::LINE_CAPTION))
                .text_size(px(tokens::CAPTION_SIZE))
                .font_weight(FontWeight::MEDIUM)
                .text_color(color)
                .child(text),
        );
    }
    div()
        .w_full()
        .flex()
        .flex_col()
        .mb(px(tokens::SPACE_3))
        .rounded(px(tokens::RADIUS_LG))
        .bg(pal.console_bg)
        .border_1()
        .border_color(pal.border)
        .child(heading)
        .child(div().w_full().flex().flex_col().children(rows))
}

/// Row of a section card: title + description on the left, control on the right.
/// `divider` draws the hairline separating this row from the one above.
pub fn setting_row(
    pal: &Palette,
    title: impl Into<SharedString>,
    desc: impl Into<SharedString>,
    control: impl IntoElement,
    divider: bool,
) -> Div {
    let desc = desc.into();
    div()
        .w_full()
        .flex()
        .items_center()
        .gap(px(tokens::CARD_PADDING_X))
        .px(px(tokens::CARD_PADDING_X))
        .py(px(tokens::ROW_PADDING_Y))
        .when(divider, |r| r.border_t_1().border_color(pal.divider))
        .child(
            div()
                .flex_1()
                .min_w(px(110.0))
                .flex()
                .flex_col()
                .gap(px(tokens::TITLE_DESC_GAP))
                .child(
                    div()
                        .line_height(px(tokens::LINE_BODY))
                        .text_size(px(tokens::BODY_SIZE))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(pal.text)
                        .child(title.into()),
                )
                .when(!desc.is_empty(), |col| {
                    col.child(
                        div()
                            .line_height(px(tokens::LINE_CAPTION))
                            .text_size(px(tokens::CAPTION_SIZE))
                            .text_color(pal.text_tertiary)
                            .child(desc),
                    )
                }),
        )
        .child(
            div()
                .min_w(px(0.0))
                .flex()
                .items_center()
                .justify_end()
                .child(control),
        )
}

/// Full-width row inside a section card with the standard card padding.
pub fn card_row(pal: &Palette, content: impl IntoElement, divider: bool) -> Div {
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .px(px(tokens::CARD_PADDING_X))
        .py(px(tokens::ROW_PADDING_Y))
        .when(divider, |r| r.border_t_1().border_color(pal.divider))
        .child(content)
}

/// Action row inside a section card: one control aligned to the right edge.
pub fn action_row(pal: &Palette, control: impl IntoElement, divider: bool) -> Div {
    div()
        .w_full()
        .flex()
        .justify_end()
        .px(px(tokens::CARD_PADDING_X))
        .py(px(tokens::ROW_PADDING_Y))
        .when(divider, |r| r.border_t_1().border_color(pal.divider))
        .child(control)
}

/// Bottom action bar with a fixed height and the standard paddings.
pub fn footer_bar(pal: &Palette, content: impl IntoElement) -> Div {
    div()
        .w_full()
        .h(px(tokens::FOOTER_HEIGHT))
        .px(px(tokens::PAGE_PADDING_X))
        .flex()
        .items_center()
        .gap(px(tokens::SPACE_2))
        .bg(pal.bg)
        .child(content)
}
