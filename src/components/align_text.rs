//! Text alignment: one place that decides where text sits inside a box.
//!
//! Components and screens anchor text through these helpers, so labels,
//! badges, tabs and buttons share the same left, center and right edges.

use egui::text::{Galley, LayoutJob, TextFormat, TextWrapping};
use egui::{Color32, FontId, Painter, Pos2, Rect, Vec2};

/// Cap-height to font-size ratio of the UI font (Segoe UI).
const CAP_HEIGHT_RATIO: f32 = 0.700;

/// Horizontal anchor of a text line inside its box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAnchor {
    Left,
    Center,
    Right,
}

impl TextAnchor {
    /// Left x of a text box of width `width` inside `rect`.
    pub fn x(self, rect: Rect, width: f32) -> f32 {
        match self {
            Self::Left => rect.left(),
            Self::Center => rect.center().x - width / 2.0,
            Self::Right => rect.right() - width,
        }
    }
}

/// Size of one line of text.
pub fn size(painter: &Painter, text: &str, font: FontId) -> Vec2 {
    if text.is_empty() {
        return Vec2::ZERO;
    }
    painter
        .layout_no_wrap(text.to_string(), font, Color32::WHITE)
        .size()
}

/// Width of one line of text.
pub fn width(painter: &Painter, text: &str, font: FontId) -> f32 {
    size(painter, text, font).x
}

/// Top y of a single-line galley whose cap-height band is centered on `center_y`.
/// Centering the whole line box pushes text down: descent and line gap add space below.
pub fn galley_top(galley: &Galley, center_y: f32) -> f32 {
    let Some(row) = galley.rows.first().filter(|r| !r.glyphs.is_empty()) else {
        return center_y - galley.size().y / 2.0;
    };
    let baseline = row.pos.y + row.glyphs[0].pos.y;
    let size = galley
        .job
        .sections
        .first()
        .map(|s| s.format.font_id.size)
        .unwrap_or(14.0);
    center_y - (baseline - size * CAP_HEIGHT_RATIO / 2.0)
}

/// Paints one line of text, optically centered inside `rect` and anchored
/// horizontally. Returns the painted text box.
pub fn paint_in(
    painter: &Painter,
    rect: Rect,
    text: &str,
    font: FontId,
    color: Color32,
    anchor: TextAnchor,
) -> Rect {
    if text.is_empty() {
        return Rect::from_min_size(Pos2::new(rect.left(), rect.center().y), Vec2::ZERO);
    }
    let galley = painter.layout_no_wrap(text.to_string(), font, color);
    let pos = Pos2::new(
        anchor.x(rect, galley.size().x),
        galley_top(&galley, rect.center().y),
    );
    let out = Rect::from_min_size(pos, galley.size());
    painter.galley(pos, galley, color);
    out
}

/// Paints one line with its left edge at `left_x`, centered on `center_y`.
pub fn paint_left(
    painter: &Painter,
    left_x: f32,
    center_y: f32,
    text: &str,
    font: FontId,
    color: Color32,
) -> Rect {
    if text.is_empty() {
        return Rect::from_min_size(Pos2::new(left_x, center_y), Vec2::ZERO);
    }
    let galley = painter.layout_no_wrap(text.to_string(), font, color);
    let pos = Pos2::new(left_x, galley_top(&galley, center_y));
    let out = Rect::from_min_size(pos, galley.size());
    painter.galley(pos, galley, color);
    out
}

/// Paints one line with its right edge at `right_x`, vertically centered on `center_y`.
pub fn paint_right(
    painter: &Painter,
    right_x: f32,
    center_y: f32,
    text: &str,
    font: FontId,
    color: Color32,
) -> Rect {
    let w = width(painter, text, font.clone());
    paint_left(painter, right_x - w, center_y, text, font, color)
}

/// Paints one truncated line inside `rect`: optically centered, anchored
/// horizontally, with an ellipsis at the right edge of the box.
pub fn paint_truncated_in(
    painter: &Painter,
    rect: Rect,
    text: &str,
    font: FontId,
    color: Color32,
    anchor: TextAnchor,
) -> Rect {
    if text.is_empty() {
        return Rect::from_min_size(Pos2::new(rect.left(), rect.center().y), Vec2::ZERO);
    }
    let mut job = LayoutJob::single_section(
        text.to_string(),
        TextFormat {
            font_id: font,
            color,
            ..Default::default()
        },
    );
    job.wrap = TextWrapping {
        max_width: rect.width().max(8.0),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    let galley = painter.layout_job(job);
    let pos = Pos2::new(
        anchor.x(rect, galley.size().x),
        galley_top(&galley, rect.center().y),
    );
    let out = Rect::from_min_size(pos, galley.size());
    painter.galley(pos, galley, color);
    out
}
