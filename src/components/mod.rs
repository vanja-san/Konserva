#![allow(unused_imports)]
//! Konserva design system on top of gpui-base behavior primitives.
//!
//! Everything visual in the app is built from these pieces:
//! - `tokens`    — spacing, radii, control sizes and the typography scale;
//! - `button`    — labelled and icon buttons with variants and states;
//! - `input`     — single-line and multiline text field shells;
//! - `scroll`    — page scroll area with a hover/scroll reveal scrollbar;
//! - `dropdown`  — select field with a scrollable popup;
//! - `toggle`    — switch;
//! - `badge`     — small metadata labels and counters;
//! - `card`      — icon tiles;
//! - `segmented` — segmented control for small sets of choices and page tabs;
//! - `feedback`  — spinner and progress bar;
//! - `empty`     — empty-state placeholder;
//! - `tooltip`   — styled card for native hover tooltips;
//! - `layout`    — page columns, sections, setting rows, footers, hairlines.

pub mod badge;
pub mod button;
pub mod card;
pub mod dropdown;
pub mod empty;
pub mod feedback;
pub mod input;
pub mod layout;
pub mod scroll;
pub mod segmented;
pub mod toggle;
pub mod tokens;
pub mod tooltip;

pub use badge::{BADGE_HEIGHT, BadgeTone, badge};
pub use button::{ButtonSize, ButtonVariant, button};
pub use card::{TileTone, tile};
pub use dropdown::{dropdown, dropdown_width};
pub use empty::empty_state;
pub use feedback::{progress_bar, progress_bar_fluid, spinner};
pub use input::{input_field, input_field_disabled, search_field, textarea_field};
pub use layout::{
    action_row, card_row, footer_bar, group_title, section, section_with_status, setting_row,
};
pub use scroll::{PageScroll, scroll_area, scroll_area_with};
pub use segmented::{Segment, segmented};
pub use toggle::{TOGGLE_HEIGHT, TOGGLE_WIDTH, toggle};
pub use tooltip::tooltip;

/// String element id.
pub fn eid(name: impl Into<String>) -> gpui::ElementId {
    gpui::ElementId::Name(name.into().into())
}

/// Name + index element id.
pub fn eid_n(name: &str, n: usize) -> gpui::ElementId {
    gpui::ElementId::NamedInteger(name.into(), n as u64)
}
