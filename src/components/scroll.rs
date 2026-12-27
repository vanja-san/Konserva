//! Shared page scroll container with a hover/scroll reveal scrollbar.
//! GPUI's `overflow_y_scroll` paints no bar, so scrollable pages share this overlay.

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

use gpui::{App, Div, Entity, IntoElement, ScrollEvent, ScrollHandle, div, prelude::*, px};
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

/// Scrollable page area driven by a handle stored per `key`.
pub fn scroll_area<T: 'static>(
    key: impl Into<String>,
    pal: &Palette,
    view: Entity<T>,
    content: impl IntoElement,
) -> Div {
    let key = key.into();
    let handle = page_handle(&key);
    scroll_area_with(key, handle, pal, view, content)
}

/// Scrollable page area with a caller-owned handle (for example the console).
pub fn scroll_area_with<T: 'static>(
    key: impl Into<String>,
    handle: ScrollHandle,
    pal: &Palette,
    view: Entity<T>,
    content: impl IntoElement,
) -> Div {
    let key = key.into();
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
        .overflow_y_scroll()
        .track_scroll(&handle)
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
        area = area.child(
            Scrollbar::vertical(&handle)
                .id(bar_id)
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
    area
}
