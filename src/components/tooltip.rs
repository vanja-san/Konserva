//! Styled tooltip card for GPUI's native `.tooltip(...)` trigger API.

use gpui::{
    AnyView, App, AppContext as _, Context, FontWeight, IntoElement, ParentElement, Render,
    SharedString, Styled, Window, div, prelude::*, px,
};

use super::tokens;
use crate::theme::Palette;

struct TooltipCard {
    text: SharedString,
    pal: Palette,
}

impl Render for TooltipCard {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // GPUI anchors native tooltips at the cursor + 1 px; transparent padding
        // offsets the visible card so it never sits under the pointer.
        div().p(px(8.0)).child(
            div()
                .id("konserva_tooltip")
                .role(gpui::Role::Tooltip)
                .px(px(7.0))
                .py(px(3.0))
                .rounded(px(tokens::RADIUS_MD))
                .bg(self.pal.popup_bg)
                .border_1()
                .border_color(self.pal.border_strong)
                .text_size(px(tokens::CAPTION_SIZE))
                .font_weight(FontWeight::MEDIUM)
                .text_color(self.pal.text)
                .whitespace_nowrap()
                .child(self.text.clone()),
        )
    }
}

/// Builds the styled tooltip view for `.tooltip(...)` triggers.
pub fn tooltip(
    text: impl Into<SharedString>,
    pal: &Palette,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    let pal = *pal;
    move |_, cx| {
        cx.new(|_| TooltipCard {
            text: text.clone(),
            pal,
        })
        .into()
    }
}
