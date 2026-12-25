use gpui::{
    App, Bounds, ClickEvent, Context, Div, FontWeight, Stateful, TitlebarOptions, Window,
    WindowBounds, WindowControlArea, WindowOptions, div, prelude::*, px, rgb, size,
};
use gpui_platform::application;

const BG: u32 = 0x202020;
const CARD: u32 = 0x272727;
const CARD_HOVER: u32 = 0x2F2F2F;
const BORDER: u32 = 0x3A3A3A;
const TEXT: u32 = 0xF2F2F2;
const TEXT_2: u32 = 0xB4B4B4;
const TEXT_3: u32 = 0x8A8A8A;
const ACCENT: u32 = 0x60CDFF;

struct Server {
    name: &'static str,
    meta: &'static str,
    status: u32,
}

const SERVERS: [Server; 3] = [
    Server {
        name: "Creative World",
        meta: "1.20.4 · Paper · Порт 25566",
        status: 0x9A9A9A,
    },
    Server {
        name: "Survival SMP",
        meta: "1.21.4 · Fabric · Порт 25565",
        status: 0x6CCB5F,
    },
    Server {
        name: "Vanilla Test",
        meta: "1.20.1 · Vanilla · Порт 25567",
        status: 0x9A9A9A,
    },
];

struct Demo;

impl Demo {
    fn card(&self, idx: usize, server: &Server) -> impl IntoElement {
        div()
            .id(("card", idx))
            .w_full()
            .h(px(68.0))
            .px(px(14.0))
            .flex()
            .items_center()
            .gap(px(12.0))
            .rounded(px(8.0))
            .bg(rgb(CARD))
            .border_1()
            .border_color(rgb(CARD))
            .hover(|s| s.bg(rgb(CARD_HOVER)).border_color(rgb(BORDER)))
            .child(
                div()
                    .size(px(40.0))
                    .rounded(px(8.0))
                    .bg(rgb(0x333333))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .size(px(10.0))
                            .rounded(px(2.0))
                            .bg(rgb(TEXT_2)),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(TEXT))
                            .child(server.name),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .font_weight(FontWeight::NORMAL)
                            .text_color(rgb(TEXT_2))
                            .child(server.meta),
                    ),
            )
            .child(
                div()
                    .size(px(8.0))
                    .rounded_full()
                    .bg(rgb(server.status)),
            )
            .child(
                div()
                    .text_size(px(14.0))
                    .text_color(rgb(TEXT_3))
                    .child("›"),
            )
    }
    fn title_button(
        id: &'static str,
        close: bool,
        glyph: &'static str,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        div()
            .id(id)
            .h_full()
            .w(px(44.0))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(11.0))
            .text_color(rgb(0xE6E6E6))
            .hover(move |s| {
                if close {
                    s.bg(rgb(0xC42B1C))
                } else {
                    s.bg(rgb(0x2E2E2E))
                }
            })
            .child(glyph)
            .on_click(on_click)
    }

    fn titlebar(&self) -> impl IntoElement {
        div()
            .id("titlebar")
            .w_full()
            .h(px(38.0))
            .flex()
            .items_center()
            .bg(rgb(0x1C1C1C))
            .window_control_area(WindowControlArea::Drag)
            .child(
                div()
                    .ml(px(12.0))
                    .size(px(16.0))
                    .rounded(px(4.0))
                    .bg(rgb(ACCENT)),
            )
            .child(
                div()
                    .ml(px(8.0))
                    .text_size(px(12.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(TEXT))
                    .child("Konserva Manager"),
            )
            .child(div().flex_1())
            // Gear placeholder cell (like our settings button).
            .child(
                div()
                    .id("gear")
                    .h_full()
                    .w(px(44.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(13.0))
                    .text_color(rgb(TEXT))
                    .hover(|s| s.bg(rgb(0x2E2E2E)))
                    .child("⚙"),
            )
            // Window buttons.
            .child(Self::title_button("min", false, "─", |_, window, _| {
                window.minimize_window()
            }))
            .child(Self::title_button("max", false, "□", |_, window, _| {
                window.zoom_window()
            }))
            .child(Self::title_button("close", true, "✕", |_, window, _| {
                window.remove_window()
            }))
    }

}

impl Render for Demo {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .bg(rgb(BG))
            .font_family("Segoe UI")
            .text_color(rgb(TEXT))
            .flex()
            .flex_col()
            .child(self.titlebar())
            .child(
                div()
                    .flex_1()
                    .px(px(16.0))
                    .pt(px(12.0))
                    .gap(px(12.0))
                    .flex()
                    .flex_col()
            // Top row: search field mock + accent button.
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex_1()
                            .h(px(34.0))
                            .px(px(12.0))
                            .flex()
                            .items_center()
                            .rounded(px(4.0))
                            .bg(rgb(0x2D2D2D))
                            .border_1()
                            .border_color(rgb(BORDER))
                            .text_size(px(13.0))
                            .text_color(rgb(TEXT_3))
                            .child("Поиск..."),
                    )
                    .child(
                        div()
                            .h(px(34.0))
                            .px(px(16.0))
                            .flex()
                            .items_center()
                            .rounded(px(4.0))
                            .bg(rgb(ACCENT))
                            .text_size(px(13.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(0x000000))
                            .child("Создать сервер"),
                    ),
            )
            // Segmented control mock.
            .child(
                div()
                    .flex()
                    .h(px(34.0))
                    .p(px(2.0))
                    .gap(px(2.0))
                    .rounded(px(8.0))
                    .bg(rgb(0x2B2B2B))
                    .border_1()
                    .border_color(rgb(BORDER))
                    .child(
                        div()
                            .px(px(12.0))
                            .flex()
                            .items_center()
                            .rounded(px(6.0))
                            .bg(rgb(0x3D3D3D))
                            .text_size(px(13.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Консоль"),
                    )
                    .child(
                        div()
                            .px(px(12.0))
                            .flex()
                            .items_center()
                            .text_size(px(13.0))
                            .text_color(rgb(TEXT_2))
                            .child("Плагины"),
                    ),
            )
            // Server cards.
            .children(
                SERVERS
                    .iter()
                    .enumerate()
                    .map(|(i, s)| self.card(i, s).into_any_element()),
            )
            // Font weight samples.
            .child(
                div()
                    .mt(px(8.0))
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .text_size(px(18.0))
                            .font_weight(FontWeight::BOLD)
                            .child("Жирный заголовок — Creative World 1.20.4"),
                    )
                    .child(
                        div()
                            .text_size(px(16.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Полужирный — Survival SMP"),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::NORMAL)
                            .child("Обычный текст: сервер остановлен, порт 25565, память 4096 МБ."),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::NORMAL)
                            .text_color(rgb(TEXT_2))
                            .child("Мелкий текст: 1.21.4 · Fabric · Порт 25565 · Java 21"),
                    ),
            )
            )
    }
}

fn main() {
    application().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(560.0), px(720.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("Konserva Manager".into()),
                    appears_transparent: true,
                    traffic_light_position: None,
                }),
                ..Default::default()
            },
            |_window, cx| cx.new(|_| Demo),
        )
        .detach();
        cx.activate(true);
    });
}
