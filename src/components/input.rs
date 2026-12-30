//! Text input presentation: single-line fields and multiline text areas
//! wrapping gpui-base's Input / Textarea editors (editing, selection, IME).

use gpui::{
    App, ClickEvent, DispatchPhase, Div, ElementId, Entity, EntityId, IntoElement, MouseButton,
    ScrollEvent, Stateful, Window, canvas, div, prelude::*, px,
};
use gpui_base::input::{Input, InputState, Textarea, TextareaState};

use super::scroll::PageScroll;
use super::tokens;
use crate::icons::{self, Icon};
use crate::theme::Palette;

/// Element ids make the shell stateful so hover styles repaint on the same frame.
fn shell_id(name: &'static str, id: EntityId) -> ElementId {
    ElementId::NamedInteger(name.into(), id.as_u64())
}

fn focused_input(state: &Entity<InputState>, window: &Window, cx: &App) -> bool {
    state
        .read(cx)
        .presentation()
        .focus_handle()
        .is_focused(window)
}

fn focused_textarea(state: &Entity<TextareaState>, window: &Window, cx: &App) -> bool {
    state
        .read(cx)
        .presentation()
        .focus_handle()
        .is_focused(window)
}

/// Single-line field shell. The caller sizes it (`.w(px(..))` / `.flex_1()`).
/// The border switches to the accent color while the editor has keyboard focus.
pub fn input_field(
    state: &Entity<InputState>,
    pal: &Palette,
    window: &Window,
    cx: &App,
) -> Stateful<Div> {
    let focused = focused_input(state, window, cx);
    gpui::div()
        .id(shell_id("input_field", state.entity_id()))
        .h(px(tokens::CONTROL_HEIGHT))
        .min_w(px(80.0))
        .px(px(tokens::CONTROL_PADDING_X))
        .flex()
        .items_center()
        .rounded(px(tokens::RADIUS_MD))
        .bg(pal.input_bg)
        .border_1()
        .border_color(if focused { pal.accent } else { pal.border })
        .text_size(px(tokens::BODY_SIZE))
        .text_color(pal.text)
        .hover(move |s| {
            let s = s.bg(pal.input_bg_hover);
            if focused {
                s
            } else {
                s.border_color(pal.border_strong)
            }
        })
        .child(Input::new(state))
}

/// Disabled single-line field (same shell, quieter colors).
pub fn input_field_disabled(
    state: &Entity<InputState>,
    pal: &Palette,
    window: &Window,
    cx: &App,
) -> Stateful<Div> {
    input_field(state, pal, window, cx)
        .text_color(pal.text_tertiary)
        .opacity(0.7)
}

/// Search field: leading magnifier icon and a clear (X) button when it has text.
pub fn search_field(
    state: &Entity<InputState>,
    pal: &Palette,
    has_text: bool,
    on_clear: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    window: &Window,
    cx: &App,
) -> Stateful<Div> {
    let focused = focused_input(state, window, cx);
    let right_pad = if has_text { 32.0 } else { 10.0 };
    gpui::div()
        .id(shell_id("search_field", state.entity_id()))
        .relative()
        .h(px(tokens::CONTROL_HEIGHT))
        .min_w(px(80.0))
        .pl(px(32.0))
        .pr(px(right_pad))
        .flex()
        .items_center()
        .rounded(px(tokens::RADIUS_MD))
        .bg(pal.input_bg)
        .border_1()
        .border_color(if focused { pal.accent } else { pal.border })
        .text_size(px(tokens::BODY_SIZE))
        .text_color(pal.text)
        .hover(move |s| {
            let s = s.bg(pal.input_bg_hover);
            if focused {
                s
            } else {
                s.border_color(pal.border_strong)
            }
        })
        .child(
            div()
                .absolute()
                .left(px(10.0))
                .top(px(0.0))
                .bottom(px(0.0))
                .flex()
                .items_center()
                .child(icons::icon(Icon::Search, 14.0, pal.text_tertiary, 1.7).into_any_element()),
        )
        .when(has_text, |field| {
            field.child(
                div()
                    .id("search_clear")
                    .absolute()
                    .right(px(6.0))
                    .top(px(0.0))
                    .bottom(px(0.0))
                    .w(px(24.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(tokens::RADIUS_SM))
                    .cursor(gpui::CursorStyle::PointingHand)
                    .hover(move |s| s.bg(pal.hover))
                    .on_click(on_clear)
                    .child(
                        icons::icon(Icon::Close, 12.0, pal.text_secondary, 1.8).into_any_element(),
                    ),
            )
        })
        .child(Input::new(state))
}

/// Multiline monospace field (for example JVM arguments).
pub fn textarea_field(
    state: &Entity<TextareaState>,
    page_scroll: Option<PageScroll>,
    pal: &Palette,
    window: &Window,
    cx: &App,
) -> Stateful<Div> {
    let focused = focused_textarea(state, window, cx);
    let wheel_state = state.clone();
    let wheel = canvas(
        |_, _, _| (),
        move |bounds, _, window, _cx| {
            let state = wheel_state.clone();
            window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture || !bounds.contains(&event.position) {
                    return;
                }
                let focused = state
                    .read(cx)
                    .presentation()
                    .focus_handle()
                    .is_focused(window);
                let delta = event.delta.pixel_delta(window.line_height());
                if !focused {
                    if let Some(page) = &page_scroll {
                        page.wheel(delta, cx);
                    }
                    cx.stop_propagation();
                    return;
                }
                let can_scroll = {
                    let state = state.read(cx);
                    let content = state.content_height_f64();
                    let viewport = f64::from(f32::from(state.input_bounds().size.height));
                    if content <= viewport {
                        false
                    } else if delta.y == px(0.0) {
                        true
                    } else {
                        let current = state.scroll_y_f64();
                        let next = (current + f64::from(f32::from(delta.y)))
                            .clamp((viewport - content).min(0.0), 0.0);
                        (next - current).abs() > f64::EPSILON
                    }
                };
                // Let the editor scroll itself so its scrollbar reveals; swallow edges so the page stays put.
                if !can_scroll {
                    cx.stop_propagation();
                }
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .right_0()
    .bottom_0();
    gpui::div()
        .id(shell_id("textarea_field", state.entity_id()))
        .relative()
        .w_full()
        .min_h(px(72.0))
        .pl(px(tokens::CONTROL_PADDING_X))
        .py(px(tokens::SPACE_2))
        .flex()
        .rounded(px(tokens::RADIUS_MD))
        .bg(pal.input_bg)
        .border_1()
        .border_color(if focused { pal.accent } else { pal.border })
        .font_family(crate::theme::FONT_MONO)
        .text_size(px(12.0))
        .text_color(pal.text)
        .cursor(gpui::CursorStyle::IBeam)
        .hover(move |s| {
            if focused {
                s
            } else {
                s.border_color(pal.border_strong)
            }
        })
        .on_mouse_down(MouseButton::Left, {
            let state = state.clone();
            move |_, window, cx| {
                state.update(cx, |state, cx| state.focus(window, cx));
            }
        })
        .child(wheel)
        .child(Textarea::new(state))
}
