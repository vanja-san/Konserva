//! Dropdown (select) component built on gpui-base's Popover: the trigger keeps
//! the field look, the popup is a scrollable list of choices with a scrollbar.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    Anchor, App, Entity, IntoElement, ScrollEvent, ScrollHandle, Window, div, prelude::*, px,
    relative,
};
use gpui_base::{
    Button as BaseButton, Disableable as _, Popover, PopoverState, Scrollbar, ScrollbarMode,
    Selectable as _,
};

use super::{eid, tokens};
use crate::icons::{self, Icon};
use crate::theme::Palette;

const BAR_IDLE: Duration = Duration::from_millis(1200);
const SCROLLBAR_GUTTER: f32 = 6.0;

/// Width that fits the longest item of a dropdown list.
pub fn dropdown_width(items: &[String]) -> f32 {
    let chars = items.iter().map(|s| s.chars().count()).max().unwrap_or(0) as f32;
    (chars * 7.2 + 40.0).clamp(88.0, 190.0).ceil()
}

#[derive(Default)]
struct ScrollUi {
    hovered: bool,
    last_scroll: Option<Instant>,
}

impl ScrollUi {
    fn visible(&self, now: Instant) -> bool {
        self.hovered
            || self
                .last_scroll
                .is_some_and(|t| now.duration_since(t) < BAR_IDLE)
    }
}

thread_local! {
    /// One persistent scroll handle per dropdown id, so the list keeps its
    /// offset and the scrollbar can track the viewport across frames.
    static LIST_SCROLL: RefCell<HashMap<&'static str, ScrollHandle>> =
        RefCell::new(HashMap::new());
    static SCROLL_UI: RefCell<HashMap<&'static str, ScrollUi>> = RefCell::new(HashMap::new());
}

fn list_scroll_handle(id: &'static str) -> ScrollHandle {
    LIST_SCROLL.with(|map| {
        map.borrow_mut()
            .entry(id)
            .or_insert_with(ScrollHandle::new)
            .clone()
    })
}

fn scroll_ui_visible(id: &'static str, now: Instant) -> bool {
    SCROLL_UI.with(|map| map.borrow().get(id).is_some_and(|ui| ui.visible(now)))
}

fn reset_scroll_ui(id: &'static str) {
    SCROLL_UI.with(|map| {
        map.borrow_mut().remove(id);
    });
}

fn set_scroll_hovered(id: &'static str, hovered: bool) -> bool {
    SCROLL_UI.with(|map| {
        let mut map = map.borrow_mut();
        let ui = map.entry(id).or_default();
        if ui.hovered == hovered {
            false
        } else {
            ui.hovered = hovered;
            true
        }
    })
}

fn mark_scrolled(id: &'static str) {
    SCROLL_UI.with(|map| {
        map.borrow_mut().entry(id).or_default().last_scroll = Some(Instant::now());
    });
}

fn schedule_bar_redraw(view: Entity<PopoverState>, cx: &mut App) {
    cx.spawn(async move |cx| {
        cx.background_executor().timer(BAR_IDLE).await;
        view.update(cx, |_, cx| cx.notify());
    })
    .detach();
}

/// Controlled dropdown.
///
/// `on_open_change` reports open/close requests (trigger click, outside click,
/// Escape); `on_pick` reports the chosen index.
#[allow(clippy::too_many_arguments)]
pub fn dropdown(
    id: &'static str,
    current: String,
    selected_idx: usize,
    width: f32,
    items: Vec<String>,
    open: bool,
    pal: &Palette,
    enabled: bool,
    on_open_change: impl Fn(bool, &mut Window, &mut gpui::App) + 'static,
    on_pick: impl Fn(usize, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let pal = *pal;
    let auto_width = width > 0.0;
    let label = div()
        .when(auto_width, |d| d.flex_none())
        .when(!auto_width, |d| d.flex_1().min_w(px(0.0)))
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .line_height(relative(1.4))
        .child(current);
    let trigger = BaseButton::new(eid(format!("{id}:trigger")))
        .h(px(tokens::CONTROL_HEIGHT))
        .when(auto_width, |b| b.flex_none())
        .when(!auto_width, |b| b.w_full())
        .px(px(tokens::CONTROL_PADDING_X))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(6.0))
        .rounded(px(tokens::RADIUS_MD))
        .bg(if open {
            pal.input_bg_hover
        } else {
            pal.input_bg
        })
        .border_1()
        .border_color(if open { pal.border_strong } else { pal.border })
        .text_size(px(tokens::BODY_SIZE))
        .text_color(if enabled { pal.text } else { pal.text_tertiary })
        .disabled(!enabled)
        .when(enabled, |b| {
            b.cursor(gpui::CursorStyle::PointingHand)
                .hover(move |s| s.bg(pal.input_bg_hover).border_color(pal.border_strong))
        })
        .child(label)
        .child(icons::icon(Icon::ChevronDown, 14.0, pal.text_tertiary, 1.7).into_any_element());

    let popup_width = if width > 0.0 { width.max(150.0) } else { 200.0 };
    let on_pick = Rc::new(on_pick);
    let handle = list_scroll_handle(id);
    if !open {
        reset_scroll_ui(id);
    }
    let scrollable = items.len() as f32 * (tokens::POPUP_ITEM_HEIGHT + 1.0) - 1.0
        + 2.0 * tokens::POPUP_PADDING
        > tokens::POPUP_MAX_HEIGHT;
    Popover::new(eid(format!("{id}:popover")))
        .anchor(Anchor::TopLeft)
        .offset(px(tokens::SPACE_1 + 1.0))
        .open(open)
        .on_open_change(move |is_open, window, cx| on_open_change(*is_open, window, cx))
        .trigger(trigger.open(open))
        .content(move |_state, _window, cx| {
            let items = items.clone();
            let on_pick = on_pick.clone();
            let handle = handle.clone();
            let view = cx.entity();
            let bar_visible = scrollable && scroll_ui_visible(id, Instant::now());
            let right_pad = if bar_visible {
                tokens::POPUP_PADDING + SCROLLBAR_GUTTER
            } else {
                tokens::POPUP_PADDING
            };
            let list = div()
                .id(eid(format!("{id}:list")))
                .w_full()
                .max_h(px(tokens::POPUP_MAX_HEIGHT))
                .overflow_y_scroll()
                .track_scroll(&handle)
                .rounded(px(tokens::RADIUS_LG))
                .on_hover({
                    let view = view.clone();
                    move |hovered, _window, cx| {
                        if *hovered {
                            if set_scroll_hovered(id, true) {
                                view.update(cx, |_, cx| cx.notify());
                            }
                        } else {
                            // Let the timer redraw after idle so the bar does not vanish on leave.
                            set_scroll_hovered(id, false);
                            schedule_bar_redraw(view.clone(), cx);
                        }
                    }
                })
                .on_scroll({
                    let view = view.clone();
                    move |_event: &ScrollEvent, _window, cx| {
                        mark_scrolled(id);
                        view.update(cx, |_, cx| cx.notify());
                        schedule_bar_redraw(view.clone(), cx);
                    }
                })
                .child(
                    div()
                        .w_full()
                        .py(px(tokens::POPUP_PADDING))
                        .pl(px(tokens::POPUP_PADDING))
                        .pr(px(right_pad))
                        .flex()
                        .flex_col()
                        .gap(px(1.0))
                        .children(items.iter().enumerate().map(|(idx, item)| {
                            let selected = idx == selected_idx;
                            let on_pick = on_pick.clone();
                            div()
                                .id(super::eid_n(&format!("{id}:item"), idx))
                                .flex_none()
                                .w_full()
                                .h(px(tokens::POPUP_ITEM_HEIGHT))
                                .px(px(tokens::POPUP_ITEM_PADDING_X))
                                .flex()
                                .items_center()
                                // Concentric with the popup: outer radius minus popup padding.
                                .rounded(px(tokens::RADIUS_MD))
                                .cursor(gpui::CursorStyle::PointingHand)
                                .text_size(px(tokens::CAPTION_SIZE))
                                .font_weight(if selected {
                                    gpui::FontWeight::SEMIBOLD
                                } else {
                                    gpui::FontWeight::NORMAL
                                })
                                .text_color(if selected { pal.accent } else { pal.text })
                                .when(selected, |d| d.bg(pal.selected))
                                .hover(move |s| if selected { s } else { s.bg(pal.hover) })
                                .child(item.clone())
                                .on_click(move |_, window, cx| {
                                    cx.stop_propagation();
                                    on_pick(idx, window, cx);
                                })
                                .into_any_element()
                        })),
                );
            let mut popup = div()
                .relative()
                .w(px(popup_width))
                .rounded(px(tokens::RADIUS_LG))
                .bg(pal.popup_bg)
                .border_1()
                .border_color(pal.border_strong)
                .shadow_lg()
                .child(list);
            if scrollable && bar_visible {
                popup = popup.child(
                    Scrollbar::vertical(&handle)
                        .mode(ScrollbarMode::Always)
                        .styles(move |s| {
                            s.track(|t| t.bg(gpui::transparent_black()).width(px(10.0)))
                                .thumb(move |t| {
                                    t.bg(pal.text_tertiary.opacity(0.7))
                                        .width(px(4.0))
                                        .inset(px(3.0))
                                        .radius(px(2.0))
                                })
                                .thumb_hover(move |t| {
                                    t.bg(pal.text_secondary)
                                        .width(px(8.0))
                                        .inset(px(1.0))
                                        .radius(px(4.0))
                                })
                                .thumb_active(move |t| {
                                    t.bg(pal.text_secondary)
                                        .width(px(8.0))
                                        .inset(px(1.0))
                                        .radius(px(4.0))
                                })
                        }),
                );
            }
            popup
        })
}
