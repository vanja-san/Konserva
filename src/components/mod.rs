#![allow(unused_imports)]
//! Konserva design system.
//!
//! Everything visual in the app is built from these pieces:
//! - `tokens`   — spacing, radii, control sizes and the typography scale;
//! - `align_text`  — horizontal text anchoring and vertical centering;
//! - `align_items` — rows, columns, trailing groups and grid insets;
//! - `button`   — labelled and icon buttons with variants and states;
//! - `input`    — single-line and multiline text fields;
//! - `dropdown` — select field with a scrollable popup;
//! - `toggle`   — animated switch;
//! - `badge`    — small metadata labels and counters;
//! - `card`     — surfaces, hoverable list rows and icon tiles;
//! - `segmented` — segmented control for small sets of choices and page tabs;
//! - `feedback` — spinner, progress bar and confirmation dialog;
//! - `empty`    — empty-state placeholder;
//! - `layout`   — page columns, sections, setting rows, footers, hairlines.
//!
//! Screens must use these components and tokens instead of raw sizes and colors.

pub mod align_items;
pub mod align_text;
pub mod badge;
pub mod button;
pub mod card;
pub mod dropdown;
pub mod empty;
pub mod feedback;
pub mod input;
pub mod layout;
pub mod segmented;
pub mod tokens;
pub mod toggle;

pub use align_items::{centered_row, column, row, row_split, trailing};
pub use align_text::{paint_in, paint_left, paint_right, paint_truncated_in, TextAnchor};
pub use badge::{badge, paint_badge, BadgeTone};
pub use button::{
    button, button_width, icon_button, icon_button_active, Button, ButtonSize, ButtonVariant,
    ControlState,
};
pub use card::{card, card_frame, list_card, paint_tile, ListCard, TileTone};
pub use dropdown::{dropdown, dropdown_loading, dropdown_width, select_index};
pub use empty::empty_state;
pub use feedback::{confirm_dialog, progress_bar, spinner};
pub use input::{multiline_input, text_input};
pub use layout::{
    action_row, card_row, footer_bar, group_title, hairline_bottom, hairline_top, muted, page,
    section, setting_row,
};
pub use segmented::{segmented, Segment};
pub use toggle::{toggle, toggle_painted};
