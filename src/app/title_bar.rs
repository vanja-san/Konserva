use gpui::{
    ClickEvent, Div, IntoElement, Stateful, Window, WindowControlArea, div, prelude::*, px,
};

use super::{App, Screen};
use crate::components::tooltip;
use crate::i18n::t;
use crate::icons::{self, Icon};
use crate::theme;

enum CaptionGlyph {
    Vector(Icon, f32),
    Window(icons::CaptionIcon),
}

#[allow(clippy::too_many_arguments)]
fn caption_cell(
    id: &'static str,
    tip: Option<&str>,
    glyph: CaptionGlyph,
    icon_size: f32,
    color: gpui::Hsla,
    pal: &theme::Palette,
    close: bool,
    active_bg: Option<gpui::Hsla>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> Stateful<Div> {
    let hover_bg = if close {
        theme::c(0xC42B1C)
    } else if pal.is_dark {
        theme::white(16.0 / 255.0)
    } else {
        theme::black(18.0 / 255.0)
    };
    let press_bg = if close {
        theme::c(0xB0271B)
    } else if pal.is_dark {
        theme::white(10.0 / 255.0)
    } else {
        theme::black(12.0 / 255.0)
    };
    let glyph: gpui::AnyElement = match glyph {
        CaptionGlyph::Vector(icon, width) => {
            icons::icon(icon, icon_size, color, width).into_any_element()
        }
        CaptionGlyph::Window(icon) => {
            let glyph = icons::caption(icon, icon_size, color);
            if close {
                glyph
                    .group_hover(id, move |s| s.text_color(theme::c(0xFFFFFF)))
                    .into_any_element()
            } else {
                glyph.into_any_element()
            }
        }
    };
    let cell = div()
        .id(id)
        .group(id)
        .h_full()
        .w(px(44.0))
        .flex()
        .items_center()
        .justify_center()
        .bg(active_bg.unwrap_or(gpui::transparent_black()))
        .hover(move |s| s.bg(hover_bg))
        .active(move |s| s.bg(press_bg))
        .on_click(move |ev, window, cx| {
            // A double click must not fire the action twice (or zoom the window).
            if ev.click_count() > 1 {
                return;
            }
            on_click(ev, window, cx);
        })
        .child(glyph);
    match tip {
        Some(tip) => cell.tooltip(tooltip(tip, pal)),
        None => cell,
    }
}

impl App {
    pub(super) fn title_bar(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let pal = self.palette;
        let lang = self.lang;
        let this = cx.entity().downgrade();
        let is_settings = self.screen == Screen::Settings;
        let with_back = self.screen != Screen::Servers;
        let maximized = window.is_maximized();

        let mut bar = div()
            .id("konserva_title")
            .relative()
            .w_full()
            .h(px(theme::TITLE_BAR_HEIGHT))
            .flex()
            .items_center()
            .bg(pal.title_bar)
            // Drawn out of flow so the 1 px divider does not shrink the centered content box.
            .child(
                div()
                    .absolute()
                    .left(px(0.0))
                    .right(px(0.0))
                    .bottom(px(0.0))
                    .h(px(1.0))
                    .bg(pal.divider),
            );

        if with_back {
            let weak = this.clone();
            bar = bar.child(
                caption_cell(
                    "title_back",
                    Some(t(lang, "back")),
                    CaptionGlyph::Vector(Icon::Back, 1.8),
                    17.0,
                    pal.text,
                    &pal,
                    false,
                    None,
                    move |_, _, cx| {
                        let _ = weak.update(cx, |app, cx| {
                            app.screen = Screen::Servers;
                            app.open_popup = None;
                            cx.notify();
                        });
                    },
                )
                .cursor(gpui::CursorStyle::PointingHand),
            );
        }

        // Only the free area next to the caption buttons drags the window.
        // The buttons stay outside it, so clicks reach them and never move the window.
        bar = bar.child(
            div()
                .id("title_drag")
                .ml(px(5.0))
                .flex_1()
                .min_w(px(0.0))
                .h_full()
                .flex()
                .items_center()
                .window_control_area(WindowControlArea::Drag)
                .child(
                    div()
                        .size(px(20.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(6.0))
                        .bg(pal.accent_soft())
                        .child(icons::icon(Icon::Cube, 13.0, pal.accent, 2.0).into_any_element()),
                )
                .child(
                    div()
                        .ml(px(9.0))
                        .h(px(20.0))
                        .flex()
                        .items_center()
                        .line_height(px(20.0))
                        .text_size(px(crate::components::tokens::SUBHEADING_SIZE))
                        .font_weight(gpui::FontWeight::NORMAL)
                        .text_color(pal.text)
                        .child(t(lang, "app_title")),
                ),
        );

        // Gear cell next to the window buttons.
        let weak = this.clone();
        bar = bar.child(
            caption_cell(
                "title_gear",
                Some(t(lang, "settings")),
                CaptionGlyph::Vector(Icon::Gear, 1.7),
                17.0,
                if is_settings { pal.accent } else { pal.text },
                &pal,
                false,
                if is_settings { Some(pal.accent_soft()) } else { None },
                move |_, _, cx| {
                    let _ = weak.update(cx, |app, cx| {
                        app.open_popup = None;
                        app.screen = Screen::Settings;
                        cx.notify();
                    });
                },
            )
            .cursor(gpui::CursorStyle::PointingHand),
        );

        bar = bar
            .child(
                caption_cell(
                    "title_min",
                    None,
                    CaptionGlyph::Window(icons::CaptionIcon::Minimize),
                    10.0,
                    pal.text,
                    &pal,
                    false,
                    None,
                    |_, window, _| window.minimize_window(),
                )
                .window_control_area(WindowControlArea::Min),
            )
            .child({
                let weak = this.clone();
                caption_cell(
                    "title_max",
                    None,
                    CaptionGlyph::Window(if maximized {
                        icons::CaptionIcon::Restore
                    } else {
                        icons::CaptionIcon::Maximize
                    }),
                    10.0,
                    pal.text,
                    &pal,
                    false,
                    None,
                    move |_, window, cx| {
                        window.zoom_window();
                        let _ = weak.update(cx, |_, cx| cx.notify());
                    },
                )
                .window_control_area(WindowControlArea::Max)
            })
            .child({
                let weak = this.clone();
                caption_cell(
                    "title_close",
                    None,
                    CaptionGlyph::Window(icons::CaptionIcon::Close),
                    10.0,
                    pal.text,
                    &pal,
                    true,
                    None,
                    move |_, window, cx| {
                        let _ = weak.update(cx, |app, _| app.request_close(window));
                    },
                )
                .window_control_area(WindowControlArea::Close)
            });
        bar
    }
}
