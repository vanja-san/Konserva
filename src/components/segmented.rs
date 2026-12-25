//! Segmented control: a compact group of mutually exclusive choices drawn as
//! one rounded track. Use it instead of a dropdown whenever there are at most
//! three options (theme, language, page tabs, small property enums).

use egui::{Color32, CornerRadius, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};

use super::align_text::{self, TextAnchor};
use super::tokens;
use crate::icons::{self, Icon};
use crate::theme::Palette;

/// One option of a segmented control: a short label, an icon, or both.
pub struct Segment<'a> {
    pub label: &'a str,
    pub icon: Option<Icon>,
}

impl<'a> Segment<'a> {
    pub fn text(label: &'a str) -> Self {
        Self { label, icon: None }
    }

    pub fn icon(icon: Icon) -> Self {
        Self {
            label: "",
            icon: Some(icon),
        }
    }

    pub fn labeled(label: &'a str, icon: Icon) -> Self {
        Self {
            label,
            icon: Some(icon),
        }
    }
}

const TRACK_PAD: f32 = 2.0;
const SEG_GAP: f32 = 2.0;
const SEGMENT_PAD_X: f32 = 12.0;
const ICON_SIZE: f32 = 16.0;
const ICON_GAP: f32 = 6.0;

fn content_width(ui: &Ui, seg: &Segment<'_>, font: egui::FontId) -> f32 {
    let text_w = if seg.label.is_empty() {
        0.0
    } else {
        align_text::width(ui.painter(), seg.label, font)
    };
    let icon_w = if seg.icon.is_some() { ICON_SIZE } else { 0.0 };
    let gap = if text_w > 0.0 && icon_w > 0.0 {
        ICON_GAP
    } else {
        0.0
    };
    (text_w + icon_w + gap).max(ICON_SIZE)
}

/// Draws a segmented control and returns the index of a clicked segment.
/// With `width == 0.0` every segment is as wide as its content; a positive
/// width stretches the track and splits it into equal segments.
pub fn segmented(
    ui: &mut Ui,
    pal: &Palette,
    id: Id,
    selected: usize,
    items: &[Segment<'_>],
    width: f32,
) -> Option<usize> {
    if items.is_empty() {
        return None;
    }
    let height = tokens::CONTROL_HEIGHT;
    let natural: Vec<f32> = items
        .iter()
        .map(|s| {
            content_width(ui, s, tokens::body_strong()) + 2.0 * SEGMENT_PAD_X
        })
        .collect();
    let inner_total: f32 =
        natural.iter().sum::<f32>() + SEG_GAP * (items.len().saturating_sub(1)) as f32;
    let total_w = if width > 0.0 {
        width
    } else {
        inner_total + 2.0 * TRACK_PAD
    };
    let (rect, _) = ui.allocate_exact_size(Vec2::new(total_w, height), Sense::hover());
    let radius_outer = CornerRadius::same(tokens::RADIUS_LG);
    let radius_inner = CornerRadius::same(tokens::RADIUS_LG - TRACK_PAD as u8);

    // Track.
    ui.painter().rect_filled(rect, radius_outer, pal.control);
    ui.painter().rect_stroke(
        rect,
        radius_outer,
        Stroke::new(1.0, pal.border),
        StrokeKind::Inside,
    );

    let track = rect.shrink(TRACK_PAD);
    // A stretched track keeps text segments compact on the left and icon-only
    // segments pinned to the right edge, with free space between the groups.
    const ICON_SEGMENT_W: f32 = 38.0;
    let is_icon = |s: &Segment<'_>| s.label.is_empty() && s.icon.is_some();
    let (seg_widths, seg_lefts): (Vec<f32>, Vec<f32>) = if width > 0.0 {
        let widths: Vec<f32> = items
            .iter()
            .enumerate()
            .map(|(i, s)| if is_icon(s) { ICON_SEGMENT_W } else { natural[i] })
            .collect();
        let mut lefts = vec![0.0; items.len()];
        let mut lx = track.left();
        for (i, seg) in items.iter().enumerate() {
            if !is_icon(seg) {
                lefts[i] = lx;
                lx += widths[i] + SEG_GAP;
            }
        }
        let mut rx = track.right();
        for (i, seg) in items.iter().enumerate().rev() {
            if is_icon(seg) {
                rx -= widths[i];
                lefts[i] = rx;
                rx -= SEG_GAP;
            }
        }
        (widths, lefts)
    } else {
        let mut lefts = Vec::with_capacity(items.len());
        let mut lx = track.left();
        for w in &natural {
            lefts.push(lx);
            lx += *w + SEG_GAP;
        }
        (natural, lefts)
    };
    let selected_fill = if pal.is_dark {
        Color32::from_rgb(0x3D, 0x3D, 0x3D)
    } else {
        pal.card
    };

    let mut clicked = None;
    for (i, seg) in items.iter().enumerate() {
        let seg_rect = Rect::from_min_size(
            Pos2::new(seg_lefts[i], track.top()),
            Vec2::new(seg_widths[i], track.height()),
        );
        let resp = ui.interact(seg_rect, id.with(i), Sense::click());
        let is_selected = i == selected;
        let hovered = resp.hovered();

        if is_selected {
            ui.painter().rect_filled(seg_rect, radius_inner, selected_fill);
            ui.painter().rect_stroke(
                seg_rect,
                radius_inner,
                Stroke::new(1.0, pal.border),
                StrokeKind::Inside,
            );
        } else if hovered {
            ui.painter().rect_filled(seg_rect, radius_inner, pal.hover);
        }

        let fg = if is_selected {
            pal.text
        } else if hovered {
            pal.text
        } else {
            pal.text_secondary
        };
        let font = if is_selected {
            tokens::body_strong()
        } else {
            tokens::body_medium()
        };
        let cw = content_width(ui, seg, font.clone());
        let start = seg_rect.center().x - cw / 2.0;
        let mut tx = start;
        if let Some(icon) = seg.icon {
            icons::draw(
                ui.painter(),
                Rect::from_center_size(
                    Pos2::new(tx + ICON_SIZE / 2.0, seg_rect.center().y),
                    Vec2::splat(ICON_SIZE),
                ),
                icon,
                fg,
                1.7,
            );
            tx += ICON_SIZE + if seg.label.is_empty() { 0.0 } else { ICON_GAP };
        }
        if !seg.label.is_empty() {
            let text_rect = Rect::from_min_max(
                Pos2::new(tx, seg_rect.top()),
                Pos2::new(seg_rect.right() - 2.0, seg_rect.bottom()),
            );
            align_text::paint_truncated_in(
                ui.painter(),
                text_rect,
                seg.label,
                font,
                fg,
                TextAnchor::Left,
            );
        }

        if resp.clicked() {
            clicked = Some(i);
        }
        if hovered {
            let _ = ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }
    clicked
}
