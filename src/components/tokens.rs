//! Design tokens: spacing, radii, control sizes and the typography scale.
//! Every component reads its measurements from here so all screens stay aligned.

use egui::FontId;

use crate::theme;

// ---------- Spacing (4 px grid) ----------
pub const SPACE_1: f32 = 4.0;
pub const SPACE_2: f32 = 8.0;
pub const SPACE_3: f32 = 12.0;
pub const SPACE_4: f32 = 16.0;
pub const SPACE_5: f32 = 20.0;
pub const SPACE_6: f32 = 24.0;

// ---------- Radii ----------
pub const RADIUS_SM: u8 = theme::RADIUS_SM;
pub const PILL_RADIUS: u8 = 10;
pub const RADIUS_MD: u8 = theme::RADIUS_MD;
pub const RADIUS_LG: u8 = theme::RADIUS_LG;
pub const RADIUS_XL: u8 = 8;

// ---------- Layout metrics ----------
/// Horizontal page margin used by every screen.
pub const PAGE_PADDING_X: f32 = SPACE_4;
/// Top gap between the title/tab bar and the first row of a screen.
pub const PAGE_PADDING_TOP: f32 = 16.0;
/// Horizontal text padding inside inputs and selects.
pub const CONTROL_PADDING_X: f32 = SPACE_3;
/// Horizontal padding inside list rows (tile inset and trailing actions inset).
pub const LIST_PADDING_X: f32 = 14.0;
/// Gap between the leading tile and the text block of a list row.
pub const LIST_TILE_GAP: f32 = SPACE_3;
/// Horizontal padding inside cards and setting rows, from the card border.
pub const CARD_PADDING_X: f32 = SPACE_4;
/// Card surfaces are flat and borderless.
pub const CARD_BORDER: f32 = 0.0;
/// Text inset inside a section card: used to align section headings with row text.
pub const CARD_TEXT_INSET: f32 = CARD_PADDING_X + CARD_BORDER;
/// Vertical padding of a setting row.
pub const ROW_PADDING_Y: f32 = 12.0;
/// Minimum width reserved for the control column of a setting row.
pub const CONTROL_COLUMN_MIN: f32 = 220.0;
/// Gap between tabs in the underline tab bar.
pub const TAB_GAP: f32 = 24.0;
/// Gap between icon buttons in a header action group.
pub const ACTION_GAP: f32 = SPACE_1 + 2.0;
/// Height of inputs, selects, icon buttons and default buttons.
pub const CONTROL_HEIGHT: f32 = 34.0;
pub const BUTTON_HEIGHT: f32 = CONTROL_HEIGHT;
pub const BUTTON_HEIGHT_SM: f32 = 28.0;
pub const ICON_BUTTON_SIZE: f32 = CONTROL_HEIGHT;
pub const ICON_SIZE: f32 = 17.0;
/// Height of a row card in the servers and add-ons lists.
pub const LIST_ITEM_HEIGHT: f32 = 66.0;
/// Height of a bottom action bar.
pub const FOOTER_HEIGHT: f32 = 50.0;
/// Height of the underline tab bar.
pub const TAB_BAR_HEIGHT: f32 = 38.0;
/// Width of the dropdown popup list before it starts scrolling.
pub const POPUP_MAX_HEIGHT: f32 = 280.0;
/// Inner padding of a dropdown popup.
pub const POPUP_PADDING: f32 = 6.0;
/// Horizontal text padding of one popup item. Popup edge + padding + item
/// padding equals `CONTROL_PADDING_X`, so item text lines up with field text.
pub const POPUP_ITEM_PADDING_X: f32 = CONTROL_PADDING_X - POPUP_PADDING - 1.0;
/// Height of one dropdown popup item.
pub const POPUP_ITEM_HEIGHT: f32 = 32.0;
/// Maximum width of a confirmation dialog.
pub const DIALOG_WIDTH: f32 = 330.0;

// ---------- Typography scale ----------
/// Page title (server name on the detail page).
pub fn display() -> FontId {
    theme::semibold(20.0)
}
/// Screen title.
pub fn title() -> FontId {
    theme::semibold(18.0)
}
/// Section / list heading.
pub fn heading() -> FontId {
    theme::semibold(15.0)
}
/// Item title.
pub fn subheading() -> FontId {
    theme::semibold(14.0)
}
/// Default body text.
pub fn body() -> FontId {
    theme::font_id(13.0)
}
/// Emphasised body text (labels on buttons, active controls).
pub fn body_strong() -> FontId {
    theme::semibold(13.0)
}
pub fn body_medium() -> FontId {
    theme::medium(13.0)
}
/// Secondary text (descriptions, metadata).
pub fn caption() -> FontId {
    theme::font_id(12.0)
}
pub fn caption_medium() -> FontId {
    theme::medium(12.0)
}
/// Small group heading above a section card.
pub fn overline() -> FontId {
    theme::semibold(12.0)
}
/// Text inside badges.
pub fn badge() -> FontId {
    theme::medium(11.0)
}
/// Monospace text for the console and code fields.
pub fn mono(size: f32) -> FontId {
    theme::mono(size)
}
