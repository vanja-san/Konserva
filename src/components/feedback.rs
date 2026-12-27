//! Feedback components: progress bar and spinner.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    Animation, AnimationExt as _, DefiniteLength, Div, ElementId, IntoElement, PathBuilder, Window,
    canvas, prelude::*, point, px, relative,
};

use crate::theme::Palette;

/// Thin rounded progress bar with a 0..1 fraction and a fixed width.
pub fn progress_bar(fraction: f32, width: f32, pal: &Palette) -> Div {
    progress_bar_with(fraction, px(width).into(), pal)
}

/// Progress bar that stretches to the available width of its parent.
pub fn progress_bar_fluid(fraction: f32, pal: &Palette) -> Div {
    progress_bar_with(fraction, relative(1.0), pal)
}

fn progress_bar_with(fraction: f32, width: DefiniteLength, pal: &Palette) -> Div {
    let fraction = fraction.clamp(0.0, 1.0);
    const BAR_HEIGHT: f32 = 5.0;
    gpui::div()
        .w(width)
        .h(px(BAR_HEIGHT))
        .rounded(px(BAR_HEIGHT / 2.0))
        .bg(pal.border)
        .when(fraction > 0.0, |bar| {
            bar.child(
                gpui::div()
                    .w(relative(fraction))
                    .min_w(px(4.0))
                    .h_full()
                    .rounded(px(BAR_HEIGHT / 2.0))
                    .bg(pal.accent),
            )
        })
}

/// Spinning loading arc (three quarters of a circle). One turn every 900 ms.
///
/// The arc start angle comes from a cell updated by the animation each frame,
/// so the canvas painter draws the current phase without its own state.
/// GPUI's animation engine skips the loop when reduced motion is requested.
pub fn spinner(id: impl Into<ElementId>, size: f32, pal: &Palette) -> impl IntoElement {
    let color = pal.accent;
    let phase = Rc::new(Cell::new(0.0f32));
    let paint_phase = phase.clone();
    let arc = canvas(
        |_b, _, _| (),
        move |bounds, _, window, _| {
            let bw = f32::from(bounds.size.width);
            let bh = f32::from(bounds.size.height);
            let side = bw.min(bh);
            let cx = f32::from(bounds.origin.x) + bw / 2.0;
            let cy = f32::from(bounds.origin.y) + bh / 2.0;
            let r = side * 0.36;
            let start = -std::f32::consts::FRAC_PI_2 + paint_phase.get() * std::f32::consts::TAU;
            let mut b = PathBuilder::stroke(px(2.0));
            let n = 20;
            for i in 0..=n {
                let a = start + i as f32 * (std::f32::consts::TAU * 0.75) / n as f32;
                let p = point(px(cx + a.cos() * r), px(cy + a.sin() * r));
                if i == 0 {
                    b.move_to(p);
                } else {
                    b.line_to(p);
                }
            }
            if let Ok(path) = b.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(px(size));

    gpui::div().size(px(size)).child(arc).with_animation(
        id,
        Animation::new(Duration::from_millis(900)).repeat(),
        move |el, delta| {
            phase.set(delta);
            el
        },
    )
}
