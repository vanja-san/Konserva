//! Button component: labelled and icon buttons with variants and sizes,
//! built on gpui-base's unstyled Button (click/keyboard/focus behavior).

use gpui::{ElementId, FontWeight, IntoElement, div, prelude::*, px};
use gpui_base::{Button as BaseButton, Disableable as _};

use super::tokens;
use crate::icons::{self, Icon};
use crate::theme::Palette;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonVariant {
    Primary,
    Secondary,
    Danger,
    Icon,
    IconDanger,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonSize {
    Sm,
    Md,
}

impl ButtonVariant {
    pub fn is_icon(self) -> bool {
        matches!(self, Self::Icon | Self::IconDanger)
    }
}

struct Colors {
    fill: gpui::Hsla,
    fill_hover: gpui::Hsla,
    fill_pressed: gpui::Hsla,
    border: gpui::Hsla,
    border_hover: gpui::Hsla,
    border_pressed: gpui::Hsla,
    fg: gpui::Hsla,
}

fn colors(variant: ButtonVariant, pal: &Palette) -> Colors {
    let clear = gpui::transparent_black();
    match variant {
        ButtonVariant::Primary => Colors {
            fill: pal.accent,
            fill_hover: pal.accent_hover,
            fill_pressed: pal.accent_pressed,
            border: clear,
            border_hover: clear,
            border_pressed: clear,
            fg: pal.on_accent,
        },
        ButtonVariant::Secondary => Colors {
            fill: pal.control,
            fill_hover: pal.hover,
            fill_pressed: pal.pressed,
            border: pal.border,
            border_hover: pal.border_strong,
            border_pressed: pal.border,
            fg: pal.text,
        },
        ButtonVariant::Danger => Colors {
            fill: pal.danger_fill,
            fill_hover: pal.danger_fill_hover,
            fill_pressed: pal.danger_fill.opacity(0.85),
            border: clear,
            border_hover: clear,
            border_pressed: clear,
            fg: crate::theme::c(0xFFFFFF),
        },
        ButtonVariant::Icon => Colors {
            fill: clear,
            fill_hover: pal.hover,
            fill_pressed: pal.pressed,
            border: clear,
            border_hover: clear,
            border_pressed: clear,
            fg: pal.text_secondary,
        },
        ButtonVariant::IconDanger => Colors {
            fill: clear,
            fill_hover: pal.danger_soft(),
            fill_pressed: pal.danger_soft(),
            border: clear,
            border_hover: clear,
            border_pressed: clear,
            fg: pal.danger,
        },
    }
}

/// Labelled or icon button. Attach `.on_click(...)` at the call site.
pub fn button(
    id: impl Into<ElementId>,
    label: &str,
    icon: Option<Icon>,
    variant: ButtonVariant,
    size: ButtonSize,
    pal: &Palette,
    enabled: bool,
) -> BaseButton {
    let c = colors(variant, pal);
    let icon_only = variant.is_icon();
    let height = if icon_only {
        tokens::ICON_BUTTON_SIZE
    } else {
        match size {
            ButtonSize::Sm => tokens::BUTTON_HEIGHT_SM,
            ButtonSize::Md => tokens::BUTTON_HEIGHT,
        }
    };
    let pad_x = if icon_only {
        0.0
    } else {
        match size {
            ButtonSize::Sm => 9.0,
            ButtonSize::Md => 12.0,
        }
    };
    let icon_size = if icon_only { tokens::ICON_SIZE } else { 15.0 };

    let mut b = BaseButton::new(id)
        .h(px(height))
        .px(px(pad_x))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .rounded(px(tokens::RADIUS_MD))
        .bg(c.fill)
        .border_1()
        .border_color(c.border)
        .text_size(px(tokens::BODY_SIZE))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(c.fg)
        .disabled(!enabled)
        .when(icon_only, |b| b.w(px(height)))
        .when(!enabled, |b| b.opacity(0.42))
        .when(enabled, |b| {
            b.cursor(gpui::CursorStyle::PointingHand)
                .hover(move |s| s.bg(c.fill_hover).border_color(c.border_hover))
                .active(move |s| s.bg(c.fill_pressed).border_color(c.border_pressed))
        });
    if let Some(ic) = icon {
        let ic = icons::icon(ic, icon_size, c.fg, 1.7).into_any_element();
        if label.is_empty() {
            b = b.child(ic);
        } else {
            // Font descenders push text ink below the line box centre, so shift the icon down to match it.
            b = b.child(div().flex_none().top(px(1.0)).child(ic));
        }
    }
    if !label.is_empty() {
        b = b.child(label.to_string());
    }
    b
}
