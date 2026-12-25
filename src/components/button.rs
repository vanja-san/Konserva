//! Button component: one painter, four visual variants, four interaction states.

use egui::{Color32, CornerRadius, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2};

use super::align_text;
use super::tokens;
use crate::icons::{self, Icon};
use crate::theme::Palette;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonVariant {
    Primary,
    Secondary,
    Ghost,
    Danger,
    Icon,
    IconDanger,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonSize {
    Sm,
    Md,
}

/// Resolved interaction state of a control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlState {
    Rest,
    Hover,
    Pressed,
    Disabled,
}

impl ControlState {
    pub fn resolve(enabled: bool, hovered: bool, pressed: bool) -> Self {
        if !enabled {
            Self::Disabled
        } else if pressed {
            Self::Pressed
        } else if hovered {
            Self::Hover
        } else {
            Self::Rest
        }
    }

    pub fn alpha(self) -> f32 {
        match self {
            Self::Disabled => 0.42,
            _ => 1.0,
        }
    }
}

impl ButtonVariant {
    pub fn is_icon(self) -> bool {
        matches!(self, Self::Icon | Self::IconDanger)
    }
}

/// Button colors resolved for a variant and state: `(fill, border, foreground)`.
pub fn resolve_colors(variant: ButtonVariant, state: ControlState, pal: &Palette) -> (Color32, Color32, Color32) {
    match (variant, state) {
        (ButtonVariant::Primary, ControlState::Pressed) => (pal.accent_pressed, Color32::TRANSPARENT, pal.on_accent),
        (ButtonVariant::Primary, ControlState::Hover) => (pal.accent_hover, Color32::TRANSPARENT, pal.on_accent),
        (ButtonVariant::Primary, _) => (pal.accent, Color32::TRANSPARENT, pal.on_accent),

        (ButtonVariant::Secondary, ControlState::Pressed) => (pal.pressed, pal.border, pal.text),
        (ButtonVariant::Secondary, ControlState::Hover) => (pal.hover, pal.border_strong, pal.text),
        (ButtonVariant::Secondary, ControlState::Disabled) => (pal.control, pal.border, pal.text),
        (ButtonVariant::Secondary, ControlState::Rest) => (pal.control, pal.border, pal.text),

        (ButtonVariant::Ghost, ControlState::Pressed) => (pal.pressed, Color32::TRANSPARENT, pal.text),
        (ButtonVariant::Ghost, ControlState::Hover) => (pal.hover, Color32::TRANSPARENT, pal.text),
        (ButtonVariant::Ghost, _) => (Color32::TRANSPARENT, Color32::TRANSPARENT, pal.text_secondary),

        (ButtonVariant::Danger, ControlState::Pressed) => (pal.danger_fill.gamma_multiply(0.85), Color32::TRANSPARENT, Color32::WHITE),
        (ButtonVariant::Danger, ControlState::Hover) => (pal.danger_fill_hover, Color32::TRANSPARENT, Color32::WHITE),
        (ButtonVariant::Danger, _) => (pal.danger_fill, Color32::TRANSPARENT, Color32::WHITE),

        (ButtonVariant::Icon, ControlState::Pressed) => (pal.pressed, Color32::TRANSPARENT, pal.text),
        (ButtonVariant::Icon, ControlState::Hover) => (pal.hover, Color32::TRANSPARENT, pal.text),
        (ButtonVariant::Icon, _) => (Color32::TRANSPARENT, Color32::TRANSPARENT, pal.text_secondary),

        (ButtonVariant::IconDanger, ControlState::Pressed) => (pal.danger_soft(), Color32::TRANSPARENT, pal.danger),
        (ButtonVariant::IconDanger, ControlState::Hover) => (pal.danger_soft(), Color32::TRANSPARENT, pal.danger),
        (ButtonVariant::IconDanger, _) => (Color32::TRANSPARENT, Color32::TRANSPARENT, pal.danger),
    }
}

/// Builder for a labelled or icon button.
pub struct Button<'a> {
    label: &'a str,
    icon: Option<Icon>,
    variant: ButtonVariant,
    size: ButtonSize,
}

impl<'a> Button<'a> {
    pub fn new(label: &'a str) -> Self {
        Self {
            label,
            icon: None,
            variant: ButtonVariant::Secondary,
            size: ButtonSize::Md,
        }
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    fn height(&self) -> f32 {
        if self.variant.is_icon() {
            tokens::ICON_BUTTON_SIZE
        } else {
            match self.size {
                ButtonSize::Sm => tokens::BUTTON_HEIGHT_SM,
                ButtonSize::Md => tokens::BUTTON_HEIGHT,
            }
        }
    }

    /// Outer width of the button, for layouts that must reserve space.
    pub fn width(&self, ui: &Ui) -> f32 {
        if self.variant.is_icon() {
            return tokens::ICON_BUTTON_SIZE;
        }
        let text_w = align_text::width(ui.painter(), self.label, tokens::body_strong());
        let icon_w = if self.icon.is_some() { 16.0 } else { 0.0 };
        let gap = if !self.label.is_empty() && self.icon.is_some() {
            7.0
        } else {
            0.0
        };
        let pad = if self.size == ButtonSize::Sm { 10.0 } else { 14.0 };
        (pad * 2.0 + text_w + icon_w + gap)
            .max(self.height())
            .ceil()
    }

    pub fn show(self, ui: &mut Ui, pal: &Palette) -> Response {
        let enabled = ui.is_enabled();
        let (width, height) = (self.width(ui), self.height());
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
        let resp = if enabled { resp } else { resp.with_new_rect(rect) };

        let state = ControlState::resolve(enabled, resp.hovered(), resp.is_pointer_button_down_on());
        let (fill, border, fg) = resolve_colors(self.variant, state, pal);
        let alpha = state.alpha();
        let painter = ui.painter();
        let radius = CornerRadius::same(tokens::RADIUS_MD);

        if fill != Color32::TRANSPARENT {
            painter.rect_filled(rect, radius, fill.gamma_multiply(alpha));
        }
        if border != Color32::TRANSPARENT {
            painter.rect_stroke(
                rect,
                radius,
                Stroke::new(1.0, border.gamma_multiply(alpha)),
                StrokeKind::Inside,
            );
        }

        if self.variant.is_icon() {
            if let Some(icon) = self.icon {
                icons::draw(
                    painter,
                    Rect::from_center_size(rect.center(), Vec2::splat(tokens::ICON_SIZE)),
                    icon,
                    fg.gamma_multiply(alpha),
                    1.7,
                );
            }
        } else {
            let font = tokens::body_strong();
            let text_w = align_text::width(painter, self.label, font.clone());
            let icon_w = if self.icon.is_some() { 16.0 } else { 0.0 };
            let gap = if !self.label.is_empty() && self.icon.is_some() {
                7.0
            } else {
                0.0
            };
            let start_x = rect.center().x - (icon_w + gap + text_w) / 2.0;
            if let Some(icon) = self.icon {
                icons::draw(
                    painter,
                    Rect::from_center_size(
                        Pos2::new(start_x + icon_w / 2.0, rect.center().y),
                        Vec2::splat(icon_w),
                    ),
                    icon,
                    fg.gamma_multiply(alpha),
                    1.7,
                );
            }
            if !self.label.is_empty() {
                align_text::paint_left(
                    painter,
                    start_x + icon_w + gap,
                    rect.center().y,
                    self.label,
                    font,
                    fg.gamma_multiply(alpha),
                );
            }
        }

        if enabled {
            resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            resp
        }
    }
}

/// Convenience wrapper around the `Button` builder.
pub fn button(
    ui: &mut Ui,
    pal: &Palette,
    label: &str,
    icon: Option<Icon>,
    variant: ButtonVariant,
) -> Response {
    let mut b = Button::new(label).variant(variant);
    if let Some(icon) = icon {
        b = b.icon(icon);
    }
    b.show(ui, pal)
}

/// Width of a labelled button, for layouts that must reserve space.
pub fn button_width(ui: &Ui, label: &str, icon: Option<Icon>, variant: ButtonVariant) -> f32 {
    let mut b = Button::new(label).variant(variant);
    if let Some(icon) = icon {
        b = b.icon(icon);
    }
    b.width(ui)
}

pub fn icon_button(ui: &mut Ui, pal: &Palette, icon: Icon, danger: bool) -> Response {
    Button::new("")
        .icon(icon)
        .variant(if danger {
            ButtonVariant::IconDanger
        } else {
            ButtonVariant::Icon
        })
        .show(ui, pal)
}

/// Icon button with an accent tint while its view is active.
pub fn icon_button_active(ui: &mut Ui, pal: &Palette, icon: Icon, active: bool) -> Response {
    let resp = Button::new("")
        .icon(icon)
        .variant(ButtonVariant::Icon)
        .show(ui, pal);
    if active {
        let painter = ui.painter();
        painter.rect_filled(
            resp.rect,
            CornerRadius::same(tokens::RADIUS_MD),
            pal.accent_soft(),
        );
        icons::draw(
            painter,
            Rect::from_center_size(resp.rect.center(), Vec2::splat(tokens::ICON_SIZE)),
            icon,
            pal.accent,
            1.7,
        );
    }
    resp
}
