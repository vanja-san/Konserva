//! Design tokens: spacing, radii, control sizes and the typography scale.
//! Compact Windows scale: 30 px controls, 13 px body text, 10 px surfaces.
//! Every component reads its measurements from here so all screens stay aligned.

use crate::theme;

// ---------- Spacing (4 px grid, plus a 6 px dense step) ----------
pub const SPACE_1: f32 = 4.0;
pub const SPACE_1_5: f32 = 6.0;
pub const SPACE_2: f32 = 8.0;
pub const SPACE_3: f32 = 12.0;
pub const SPACE_4: f32 = 16.0;
pub const SPACE_5: f32 = 20.0;

// ---------- Radii ----------
pub const RADIUS_SM: f32 = theme::RADIUS_SM;
pub const PILL_RADIUS: f32 = 9.0;
pub const RADIUS_MD: f32 = theme::RADIUS_MD;
pub const RADIUS_LG: f32 = theme::RADIUS_LG;
/// Small icon tiles inside list rows.
pub const TILE_RADIUS: f32 = 10.0;

// ---------- Layout metrics ----------
pub const PAGE_PADDING_X: f32 = SPACE_3;
pub const PAGE_PADDING_TOP: f32 = SPACE_3;
pub const CONTROL_PADDING_X: f32 = 10.0;
pub const LIST_PADDING_X: f32 = SPACE_3;
pub const LIST_TILE_GAP: f32 = 10.0;
pub const CARD_PADDING_X: f32 = SPACE_3;
pub const ROW_PADDING_Y: f32 = 8.0;
/// Gap between a title and the description or hint below it.
pub const TITLE_DESC_GAP: f32 = 2.0;
pub const ACTION_GAP: f32 = 6.0;
pub const CONTROL_HEIGHT: f32 = 30.0;
pub const BUTTON_HEIGHT: f32 = CONTROL_HEIGHT;
pub const BUTTON_HEIGHT_SM: f32 = 26.0;
pub const ICON_BUTTON_SIZE: f32 = CONTROL_HEIGHT;
pub const ICON_SIZE: f32 = 16.0;
pub const LIST_ITEM_HEIGHT: f32 = 56.0;
pub const FOOTER_HEIGHT: f32 = 46.0;
pub const POPUP_MAX_HEIGHT: f32 = 260.0;
pub const POPUP_PADDING: f32 = 4.0;
pub const POPUP_ITEM_PADDING_X: f32 = CONTROL_PADDING_X - POPUP_PADDING - 1.0;
pub const POPUP_ITEM_HEIGHT: f32 = 26.0;
pub const DIALOG_WIDTH: f32 = 340.0;
pub const DIALOG_WIDTH_WIDE: f32 = 460.0;
pub const DIALOG_SCREEN_MARGIN: f32 = 16.0;

// ---------- Typography scale (font sizes in px) ----------
pub const DISPLAY_SIZE: f32 = 19.0;
pub const TITLE_SIZE: f32 = 17.0;
pub const HEADING_SIZE: f32 = 15.0;
pub const SUBHEADING_SIZE: f32 = 13.0;
pub const BODY_SIZE: f32 = 13.0;
pub const CAPTION_SIZE: f32 = 12.0;
pub const OVERLINE_SIZE: f32 = 11.0;
pub const BADGE_SIZE: f32 = 11.0;

// ---------- Line heights (px, paired with the sizes above) ----------
pub const LINE_DISPLAY: f32 = 24.0;
pub const LINE_TITLE: f32 = 22.0;
pub const LINE_HEADING: f32 = 20.0;
pub const LINE_BODY: f32 = 18.0;
pub const LINE_CAPTION: f32 = 16.0;
