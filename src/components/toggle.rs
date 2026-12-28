//! Switch (toggle) component built on gpui-base's unstyled Switch, with the
//! Konserva track and thumb styling.

use gpui::{ClickEvent, ElementId, IntoElement, Window, prelude::*, px};
use gpui_base::{Switch, SwitchThumb, SwitchTrack};

use crate::theme::Palette;

pub const TOGGLE_WIDTH: f32 = 34.0;
pub const TOGGLE_HEIGHT: f32 = 18.0;
const THUMB_SIZE: f32 = 12.0;

/// Controlled switch. `on_change(next, ev, window, app)` reports the new value.
pub fn toggle(
    id: &'static str,
    value: bool,
    pal: &Palette,
    on_change: impl Fn(bool, &ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> Switch {
    let knob = if value {
        pal.on_accent
    } else {
        pal.text_secondary
    };
    Switch::new(id)
        .checked(value)
        .cursor(gpui::CursorStyle::PointingHand)
        .on_change(on_change)
        .child(
            SwitchTrack::new(ElementId::Name(format!("{id}:track").into()))
                .checked(value)
                .w(px(TOGGLE_WIDTH))
                .h(px(TOGGLE_HEIGHT))
                .px(px(3.0))
                .flex()
                .items_center()
                .rounded(px(TOGGLE_HEIGHT / 2.0))
                .bg(if value { pal.accent } else { pal.control })
                .border_1()
                .border_color(if value { pal.accent } else { pal.border_strong })
                .when(value, |t| t.justify_end())
                .when(!value, |t| t.justify_start())
                .child(
                    SwitchThumb::new(value)
                        .size(px(THUMB_SIZE))
                        .rounded(px(THUMB_SIZE / 2.0))
                        .bg(knob),
                ),
        )
}
