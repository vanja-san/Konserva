use gpui::{FontWeight, IntoElement, prelude::*, px};

use super::App;
use crate::components::button::{ButtonSize, ButtonVariant, button};
use crate::components::{tokens, tooltip};
use crate::icons::{self, Icon};
use crate::i18n::t;
use crate::theme;

impl App {
    pub(super) fn status_bar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let pal = self.palette;
        let lang = self.lang;
        let total = self.servers.len();
        let running = self.processes.running_count();
        let weak = cx.entity().downgrade();

        let item = |id: &'static str, icon: Icon, color: gpui::Hsla, text: String, tip: String| {
            gpui::div()
                .id(id)
                .flex()
                .items_center()
                .gap(px(5.0))
                .tooltip(tooltip(tip, &pal))
                .child(icons::icon(icon, 12.0, color, 1.6).into_any_element())
                .child(
                    gpui::div()
                        .text_size(px(tokens::CAPTION_SIZE))
                        .text_color(pal.text_secondary)
                        .child(text),
                )
        };

        let java_name = self
            .config
            .java_installations
            .iter()
            .find(|j| Some(&j.id) == self.config.default_java_id.as_ref())
            .map(|j| j.name.clone());

        let mut right = gpui::div()
            .flex()
            .items_center()
            .gap(px(12.0))
            .child(
                gpui::div()
                    .text_size(px(tokens::CAPTION_SIZE))
                    .text_color(pal.text_tertiary)
                    .child(format!("v{}", crate::model::APP_VERSION)),
            );

        if let Some((percent, _)) = &self.update_applying {
            right = right.child(
                gpui::div()
                    .h(px(18.0))
                    .px(px(8.0))
                    .flex()
                    .items_center()
                    .rounded(px(tokens::PILL_RADIUS))
                    .bg(pal.accent_soft())
                    .text_size(px(tokens::CAPTION_SIZE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(pal.accent)
                    .child(format!("{} {:.0}%", t(lang, "status_update"), percent)),
            );
        } else if self.update_checking {
            right = right.child(
                gpui::div()
                    .text_size(px(12.0))
                    .text_color(pal.text_tertiary)
                    .child(t(lang, "status_checking")),
            );
        } else if let Some(upd) = self.update_available.clone() {
            let weak = weak.clone();
            right = right.child(
                button(
                    "status_update_btn",
                    &format!("{} v{}", t(lang, "status_update"), upd.version),
                    None,
                    ButtonVariant::Primary,
                    ButtonSize::Sm,
                    &pal,
                    true,
                )
                .h(px(20.0))
                .px(px(8.0))
                .text_size(px(tokens::CAPTION_SIZE))
                .on_click(move |_, _, cx| {
                    let _ = weak.update(cx, |app, cx| {
                        app.update_confirm = true;
                        cx.notify();
                    });
                }),
            );
        }

        gpui::div()
            .w_full()
            .h(px(theme::STATUS_BAR_HEIGHT))
            .px(px(crate::components::tokens::PAGE_PADDING_X))
            .flex()
            .items_center()
            .gap(px(14.0))
            .bg(pal.title_bar)
            .border_t_1()
            .border_color(pal.divider)
            .child(item(
                "status_servers_item",
                Icon::Server,
                pal.text_tertiary,
                total.to_string(),
                t(lang, "status_servers").to_string(),
            ))
            .child(item(
                "status_running_item",
                Icon::Check,
                if running > 0 { pal.success } else { pal.text_tertiary },
                running.to_string(),
                t(lang, "status_running").to_string(),
            ))
            .child(item(
                "status_cpu_item",
                Icon::Cpu,
                pal.text_tertiary,
                format!("{:.0}%", self.cpu_usage),
                t(lang, "status_cpu").to_string(),
            ))
            .child(item(
                "status_memory_item",
                Icon::Memory,
                pal.text_tertiary,
                format!("{} MB", self.used_memory_mb),
                t(lang, "status_memory").to_string(),
            ))
            .when_some(java_name, |bar, name| {
                bar.child(item(
                    "status_java_item",
                    Icon::Java,
                    pal.text_tertiary,
                    name,
                    t(lang, "status_java").to_string(),
                ))
            })
            .child(gpui::div().flex_1())
            .child(right)
    }
}
