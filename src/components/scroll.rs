//! Shared page scroll container with a hover/scroll reveal scrollbar.
//! GPUI's `overflow_y_scroll` paints no bar, so scrollable pages share this overlay.

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

use gpui::{
    App, Div, Entity, EntityId, IntoElement, Pixels, Point, ScrollEvent, ScrollHandle, div, point,
    prelude::*, px,
};
use gpui_base::{Scrollbar, ScrollbarMode};

use super::eid;
use crate::theme::Palette;

const BAR_IDLE: Duration = Duration::from_millis(1200);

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
                .is_some_and(|t| now.saturating_duration_since(t) < BAR_IDLE)
    }
}

thread_local! {
    /// One persistent handle per scroll area, so the offset survives re-renders.
    static PAGE_SCROLL: RefCell<HashMap<String, ScrollHandle>> = RefCell::new(HashMap::new());
    static PAGE_UI: RefCell<HashMap<String, ScrollUi>> = RefCell::new(HashMap::new());
}

fn page_handle(key: &str) -> ScrollHandle {
    PAGE_SCROLL.with(|map| {
        map.borrow_mut()
            .entry(key.to_string())
            .or_insert_with(ScrollHandle::new)
            .clone()
    })
}

fn page_visible(key: &str, now: Instant) -> bool {
    PAGE_UI.with(|map| map.borrow().get(key).is_some_and(|ui| ui.visible(now)))
}

fn set_hovered(key: &str, hovered: bool) -> bool {
    PAGE_UI.with(|map| {
        let mut map = map.borrow_mut();
        let ui = map.entry(key.to_string()).or_default();
        if ui.hovered == hovered {
            false
        } else {
            ui.hovered = hovered;
            true
        }
    })
}

fn mark_scrolled(key: &str) {
    PAGE_UI.with(|map| {
        map.borrow_mut()
            .entry(key.to_string())
            .or_default()
            .last_scroll = Some(Instant::now());
    })
}

fn schedule_redraw<T: 'static>(view: Entity<T>, cx: &mut App) {
    cx.spawn(async move |cx| {
        cx.background_executor().timer(BAR_IDLE).await;
        view.update(cx, |_, cx| cx.notify());
    })
    .detach();
}

/// Wheel target for a page area, so a nested control can relay scroll steps.
#[derive(Clone)]
pub struct PageScroll {
    key: String,
    handle: ScrollHandle,
    view: EntityId,
}

impl PageScroll {
    /// Resolves the persistent handle of the scroll area rendered under `key`.
    pub fn new<T: 'static>(key: &str, view: &Entity<T>) -> Self {
        Self {
            key: key.to_string(),
            handle: page_handle(key),
            view: view.entity_id(),
        }
    }

    /// Moves the page by `delta`, clamping at its edges and refreshing the bar.
    pub fn wheel(&self, delta: Point<Pixels>, cx: &mut App) {
        let offset = self.handle.offset();
        let max = self.handle.max_offset();
        let next = point(
            (offset.x + delta.x).clamp(-max.x, px(0.0)),
            (offset.y + delta.y).clamp(-max.y, px(0.0)),
        );
        if next == offset {
            return;
        }
        self.handle.set_offset(next);
        mark_scrolled(&self.key);
        cx.notify(self.view);
        let view = self.view;
        cx.spawn(async move |cx| {
            cx.background_executor().timer(BAR_IDLE).await;
            cx.update(|cx| cx.notify(view));
        })
        .detach();
    }
}

/// Scrollable page area driven by a handle stored per `key`.
pub fn scroll_area<T: 'static>(
    key: impl Into<String>,
    pal: &Palette,
    view: Entity<T>,
    content: impl IntoElement,
) -> Div {
    let key = key.into();
    let handle = page_handle(&key);
    scroll_area_inner(key, handle, pal, view, content, false)
}

/// Scrollable area with a caller-owned handle, scrolling on both axes.
pub fn scroll_area_with<T: 'static>(
    key: impl Into<String>,
    handle: ScrollHandle,
    pal: &Palette,
    view: Entity<T>,
    content: impl IntoElement,
) -> Div {
    let key = key.into();
    scroll_area_inner(key, handle, pal, view, content, true)
}

fn scroll_area_inner<T: 'static>(
    key: String,
    handle: ScrollHandle,
    pal: &Palette,
    view: Entity<T>,
    content: impl IntoElement,
    both_axes: bool,
) -> Div {
    let pal = *pal;
    let bar_visible = page_visible(&key, Instant::now());

    let hover_view = view.clone();
    let hover_key = key.clone();
    let scroll_view = view.clone();
    let scroll_key = key.clone();
    let id_key = key.clone();
    let bar_id = eid(format!("{key}:bar"));

    let scroll = div()
        .id(eid(id_key))
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .track_scroll(&handle)
        .when(both_axes, |d| d.flex().items_start().overflow_x_scroll())
        .overflow_y_scroll()
        .on_hover(move |hovered, _window, cx| {
            if set_hovered(&hover_key, *hovered) {
                hover_view.update(cx, |_, cx| cx.notify());
            }
        })
        .on_scroll(move |_event: &ScrollEvent, _window, cx| {
            mark_scrolled(&scroll_key);
            scroll_view.update(cx, |_, cx| cx.notify());
            schedule_redraw(scroll_view.clone(), cx);
        })
        .child(content);

    let mut area = div().relative().flex().flex_col().w_full().child(scroll);
    if bar_visible {
        let bar = if both_axes {
            Scrollbar::new(&handle)
        } else {
            Scrollbar::vertical(&handle)
        };
        area = area.child(bar.id(bar_id).mode(ScrollbarMode::Always).styles(move |s| {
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
        }));
    }
    area
}
