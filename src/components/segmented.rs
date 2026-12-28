//! Segmented control: a compact group of mutually exclusive choices drawn as
//! one rounded track. Text segments stay compact on the left; icon-only
//! segments sit at the right edge, with free space between the groups.

use std::rc::Rc;

use gpui::{ClickEvent, FontWeight, IntoElement, SharedString, Window, prelude::*, px};
use gpui_base::{Button as BaseButton, Disableable as _};

use super::{eid_n, tokens, tooltip};
use crate::icons::{self, Icon};
use crate::theme::Palette;

/// One option of a segmented control: a short label, an icon, or both.
#[derive(Clone)]
pub struct Segment {
    pub label: SharedString,
    pub icon: Option<Icon>,
    tooltip: Option<SharedString>,
}

impl Segment {
    pub fn text(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            tooltip: None,
        }
    }

    /// Segment with a leading icon and a visible label.
    pub fn with_icon(label: impl Into<SharedString>, icon: Icon) -> Self {
        Self {
            label: label.into(),
            icon: Some(icon),
            tooltip: None,
        }
    }

    /// Icon-only segment, pinned to the right edge of a fixed-width control.
    pub fn icon(icon: Icon, tip: impl Into<SharedString>) -> Self {
        Self {
            label: SharedString::from(""),
            icon: Some(icon),
            tooltip: Some(tip.into()),
        }
    }
}

const TRACK_PAD: f32 = 2.0;
const TRACK_BORDER: f32 = 1.0;
const SEG_GAP: f32 = 2.0;
const SEGMENT_PAD_X: f32 = 11.0;
const ICON_SEGMENT_W: f32 = 36.0;
/// Segments get a fixed pixel height: a percentage height inside the auto-sized
/// row would collapse the fill to the text line and look thin. The track border
/// is part of the box, so it must be subtracted to keep the inset even.
const SEGMENT_HEIGHT: f32 = tokens::CONTROL_HEIGHT - 2.0 * (TRACK_PAD + TRACK_BORDER);
/// The track uses the control radius; inner segments subtract the inset so
/// the selected fill stays concentric with the track.
const TRACK_RADIUS: f32 = tokens::RADIUS_MD;
const SEGMENT_RADIUS: f32 = TRACK_RADIUS - (TRACK_PAD + TRACK_BORDER);

/// Segmented control. `width == None` sizes the track to its content; a
/// fixed width stretches it and pins icon-only segments to the right.
pub fn segmented(
    id: &'static str,
    selected: usize,
    items: Vec<Segment>,
    width: Option<f32>,
    pal: &Palette,
    enabled: bool,
    on_select: impl Fn(usize, &ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let on_select = Rc::new(on_select);
    let pal = *pal;
    let selected_fill = pal.accent.opacity(if pal.is_dark { 0.28 } else { 0.20 });
    let selected_border = pal.accent.opacity(0.55);
    let icon_only = |s: &Segment| s.label.is_empty() && s.icon.is_some();

    let mut text_segs = Vec::new();
    let mut icon_segs = Vec::new();
    for (i, seg) in items.iter().enumerate() {
        let is_selected = i == selected;
        let fg = if is_selected {
            pal.accent
        } else {
            pal.text_secondary
        };
        let weight = if is_selected {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        };
        let mut b = BaseButton::new(eid_n(id, i))
            .h(px(SEGMENT_HEIGHT))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(6.0))
            .rounded(px(SEGMENT_RADIUS))
            .text_size(px(tokens::BODY_SIZE))
            .font_weight(weight)
            .text_color(fg)
            .role(gpui::Role::Tab)
            .selected(is_selected)
            .bg(if is_selected {
                selected_fill
            } else {
                gpui::transparent_black()
            })
            .border_1()
            .border_color(if is_selected {
                selected_border
            } else {
                gpui::transparent_black()
            })
            .disabled(!enabled)
            .when(enabled, |b| {
                b.cursor(gpui::CursorStyle::PointingHand)
                    .hover(move |s| if is_selected { s } else { s.bg(pal.hover) })
            })
            .on_click({
                let on_select = on_select.clone();
                move |ev, w, cx| on_select(i, ev, w, cx)
            })
            .when_some(seg.tooltip.clone(), |b, text| {
                b.tooltip(tooltip(text, &pal))
            });
        if let Some(icon) = seg.icon {
            b = b.child(icons::icon(icon, 16.0, fg, 1.7).into_any_element());
        }
        if !seg.label.is_empty() {
            b = b.child(seg.label.clone());
        }
        if icon_only(seg) {
            icon_segs.push(b.w(px(ICON_SEGMENT_W)).px(px(0.)).into_any_element());
        } else {
            text_segs.push(
                b.px(px(SEGMENT_PAD_X))
                    .whitespace_nowrap()
                    .into_any_element(),
            );
        }
    }

    let natural = width.is_none();
    let mut track = gpui::div()
        .id(id)
        .h(px(tokens::CONTROL_HEIGHT))
        .p(px(TRACK_PAD))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(SEG_GAP))
        .rounded(px(TRACK_RADIUS))
        .bg(pal.input_bg)
        .border_1()
        .border_color(pal.border);
    track = match width {
        Some(w) => track.w(px(w)),
        None => track,
    };
    let mut left = gpui::div()
        .flex()
        .items_center()
        .gap(px(SEG_GAP))
        .children(text_segs);
    if natural {
        left = left.flex_1();
    }
    track = track.child(left);
    if natural && !icon_segs.is_empty() {
        track = track.flex_1();
    }
    if !icon_segs.is_empty() {
        track = track.when(!natural, |t| t.justify_between()).child(
            gpui::div()
                .flex()
                .items_center()
                .gap(px(SEG_GAP))
                .children(icon_segs),
        );
    }
    track
}
