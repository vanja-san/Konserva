use std::sync::Arc;

use egui::{Color32, FontData, FontDefinitions, FontFamily, FontId, Pos2, Visuals};

use crate::model::ThemeMode;

pub const TITLE_BAR_HEIGHT: f32 = 38.0;
pub const STATUS_BAR_HEIGHT: f32 = 30.0;
pub const WINDOW_WIDTH: f32 = 560.0;
pub const WINDOW_HEIGHT: f32 = 720.0;
pub const WINDOW_MIN_WIDTH: f32 = 560.0;
pub const WINDOW_MIN_HEIGHT: f32 = 520.0;
pub const CARD_HEIGHT: f32 = 74.0;

// Fluent geometry: controls use 4 px corners, surfaces use 8 px.
pub const RADIUS_SM: u8 = 4;
pub const RADIUS_MD: u8 = 4;
pub const RADIUS_LG: u8 = 8;

pub const FAMILY_MEDIUM: &str = "InterMedium";
pub const FAMILY_SEMIBOLD: &str = "InterSemiBold";
pub const FAMILY_BOLD: &str = "InterBold";
pub const FAMILY_MONO: &str = "JetBrainsMono";

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub is_dark: bool,
    pub bg: Color32,
    pub title_bar: Color32,
    pub card: Color32,
    pub card_hover: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub divider: Color32,
    pub text: Color32,
    pub text_secondary: Color32,
    pub text_tertiary: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_pressed: Color32,
    pub on_accent: Color32,
    /// Critical foreground (icons, inline messages).
    pub danger: Color32,
    pub danger_hover: Color32,
    /// Critical button fill with white text.
    pub danger_fill: Color32,
    pub danger_fill_hover: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub input_bg: Color32,
    pub input_bg_hover: Color32,
    /// Fill of standard (secondary) buttons at rest.
    pub control: Color32,
    pub hover: Color32,
    pub pressed: Color32,
    pub selected: Color32,
    pub console_bg: Color32,
    pub console_text: Color32,
    pub popup_bg: Color32,
    pub overlay: Color32,
    pub status_gray: Color32,
}

impl Palette {
    /// Windows 11 dark: neutral layers, light blue accent with black text,
    /// subtle white tints for strokes and hover states.
    pub fn dark() -> Self {
        Self {
            is_dark: true,
            bg: Color32::from_rgb(0x1C, 0x1C, 0x1C),
            title_bar: Color32::from_rgb(0x1C, 0x1C, 0x1C),
            card: Color32::from_rgb(0x27, 0x27, 0x27),
            card_hover: Color32::from_rgb(0x30, 0x30, 0x30),
            border: Color32::from_white_alpha(20),
            border_strong: Color32::from_white_alpha(40),
            divider: Color32::from_white_alpha(15),
            text: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            text_secondary: Color32::from_white_alpha(204),
            text_tertiary: Color32::from_white_alpha(138),
            accent: Color32::from_rgb(0x60, 0xCD, 0xFF),
            accent_hover: Color32::from_rgb(0x99, 0xEB, 0xFF),
            accent_pressed: Color32::from_rgb(0x42, 0xB8, 0xE8),
            on_accent: Color32::from_rgb(0x00, 0x00, 0x00),
            danger: Color32::from_rgb(0xFF, 0x99, 0xA4),
            danger_hover: Color32::from_rgb(0xFF, 0xB3, 0xBB),
            danger_fill: Color32::from_rgb(0xC4, 0x2B, 0x1C),
            danger_fill_hover: Color32::from_rgb(0xD1, 0x3A, 0x2D),
            success: Color32::from_rgb(0x6C, 0xCB, 0x5F),
            warning: Color32::from_rgb(0xF5, 0xC4, 0x51),
            input_bg: Color32::from_rgb(0x30, 0x30, 0x30),
            input_bg_hover: Color32::from_rgb(0x37, 0x37, 0x37),
            control: Color32::from_white_alpha(16),
            hover: Color32::from_white_alpha(24),
            pressed: Color32::from_white_alpha(14),
            selected: Color32::from_rgba_unmultiplied(0x60, 0xCD, 0xFF, 38),
            console_bg: Color32::from_rgb(0x0C, 0x0C, 0x0C),
            console_text: Color32::from_rgb(0xCC, 0xCC, 0xCC),
            popup_bg: Color32::from_rgb(0x2C, 0x2C, 0x2C),
            overlay: Color32::from_black_alpha(140),
            status_gray: Color32::from_white_alpha(110),
        }
    }

    /// Windows 11 light: near-white backdrop, white cards, deep blue accent
    /// with white text, subtle black tints for strokes and hover states.
    pub fn light() -> Self {
        Self {
            is_dark: false,
            bg: Color32::from_rgb(0xF3, 0xF3, 0xF3),
            title_bar: Color32::from_rgb(0xF3, 0xF3, 0xF3),
            card: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            card_hover: Color32::from_rgb(0xF9, 0xF9, 0xF9),
            border: Color32::from_black_alpha(20),
            border_strong: Color32::from_black_alpha(44),
            divider: Color32::from_black_alpha(15),
            text: Color32::from_rgb(0x1A, 0x1A, 0x1A),
            text_secondary: Color32::from_black_alpha(160),
            text_tertiary: Color32::from_black_alpha(112),
            accent: Color32::from_rgb(0x00, 0x5F, 0xB8),
            accent_hover: Color32::from_rgb(0x1A, 0x6F, 0xC0),
            accent_pressed: Color32::from_rgb(0x00, 0x4A, 0x91),
            on_accent: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            danger: Color32::from_rgb(0xC4, 0x2B, 0x1C),
            danger_hover: Color32::from_rgb(0xD1, 0x3A, 0x2D),
            danger_fill: Color32::from_rgb(0xC4, 0x2B, 0x1C),
            danger_fill_hover: Color32::from_rgb(0xD1, 0x3A, 0x2D),
            success: Color32::from_rgb(0x0F, 0x7B, 0x0F),
            warning: Color32::from_rgb(0x9D, 0x5D, 0x00),
            input_bg: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            input_bg_hover: Color32::from_rgb(0xF7, 0xF7, 0xF7),
            control: Color32::from_black_alpha(11),
            hover: Color32::from_black_alpha(15),
            pressed: Color32::from_black_alpha(9),
            selected: Color32::from_rgba_unmultiplied(0x00, 0x5F, 0xB8, 26),
            console_bg: Color32::from_rgb(0x0C, 0x0C, 0x0C),
            console_text: Color32::from_rgb(0xCC, 0xCC, 0xCC),
            popup_bg: Color32::from_rgb(0xF9, 0xF9, 0xF9),
            overlay: Color32::from_black_alpha(90),
            status_gray: Color32::from_black_alpha(100),
        }
    }

    /// Accent tint used behind icons and badges.
    pub fn accent_soft(&self) -> Color32 {
        let a = if self.is_dark { 0x26 } else { 0x1A };
        Color32::from_rgba_unmultiplied(self.accent.r(), self.accent.g(), self.accent.b(), a)
    }

    /// Danger tint used for destructive icon tiles.
    pub fn danger_soft(&self) -> Color32 {
        let a = if self.is_dark { 0x26 } else { 0x1A };
        Color32::from_rgba_unmultiplied(self.danger.r(), self.danger.g(), self.danger.b(), a)
    }
}

pub fn palette_for(mode: ThemeMode) -> Palette {
    match mode {
        ThemeMode::Dark => Palette::dark(),
        ThemeMode::Light => Palette::light(),
        ThemeMode::System => {
            if system_is_dark() {
                Palette::dark()
            } else {
                Palette::light()
            }
        }
    }
}

/// Reads the Windows `AppsUseLightTheme` preference (0 means dark).
pub fn system_is_dark() -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Registry::{
            HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW,
        };
        let subkey: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\0"
            .encode_utf16()
            .collect();
        let value: Vec<u16> = "AppsUseLightTheme\0".encode_utf16().collect();
        let mut data: u32 = 1;
        let mut size = std::mem::size_of::<u32>() as u32;
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_DWORD,
                std::ptr::null_mut(),
                &mut data as *mut u32 as *mut std::ffi::c_void,
                &mut size,
            )
        };
        if status == 0 {
            return data == 0;
        }
    }
    true
}

pub fn font_id(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FAMILY_MEDIUM.into()))
}

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FAMILY_SEMIBOLD.into()))
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FAMILY_BOLD.into()))
}

pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FAMILY_MONO.into()))
}

/// Installs the system UI fonts: Segoe UI (regular, semibold, bold) for the
/// interface and Consolas for the console. No fonts are bundled into the
/// executable; the faces are read from the Windows font folder at startup.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let dir = std::env::var_os("WINDIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(r"C:\Windows"))
        .join("Fonts");

    let add = |fonts: &mut FontDefinitions, name: &str, file: &str| {
        let path = dir.join(file);
        match std::fs::read(&path) {
            Ok(bytes) => {
                let data = FontData::from_owned(bytes);
                fonts.font_data.insert(name.to_string(), Arc::new(data));
            }
            Err(err) => {
                crate::log::warn("theme", format!("cannot load font {}: {err}", path.display()));
            }
        }
    };
    add(&mut fonts, "segui_regular", "segoeui.ttf");
    add(&mut fonts, "segui_semibold", "seguisb.ttf");
    add(&mut fonts, "segui_bold", "segoeuib.ttf");
    add(&mut fonts, "consolas", "consola.ttf");
    // Fallbacks for characters Segoe UI does not have (arrows, symbols, emoji).
    add(&mut fonts, "segui_symbol", "seguisym.ttf");
    add(&mut fonts, "segui_emoji", "seguiemj.ttf");

    fonts.families.insert(
        FontFamily::Proportional,
        vec![
            "segui_regular".to_string(),
            "segui_semibold".to_string(),
            "segui_symbol".to_string(),
            "segui_emoji".to_string(),
        ],
    );
    fonts.families.insert(
        FontFamily::Monospace,
        vec![
            "consolas".to_string(),
            "segui_symbol".to_string(),
            "segui_emoji".to_string(),
        ],
    );
    fonts.families.insert(
        FontFamily::Name(FAMILY_MEDIUM.into()),
        vec!["segui_regular".to_string()],
    );
    fonts.families.insert(
        FontFamily::Name(FAMILY_SEMIBOLD.into()),
        vec!["segui_semibold".to_string(), "segui_regular".to_string()],
    );
    fonts.families.insert(
        FontFamily::Name(FAMILY_BOLD.into()),
        vec!["segui_bold".to_string(), "segui_regular".to_string()],
    );
    fonts.families.insert(
        FontFamily::Name(FAMILY_MONO.into()),
        vec!["consolas".to_string()],
    );

    ctx.set_fonts(fonts);
}

/// Blends two colors; `t` in 0..=1.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(
        l(a.r(), b.r()),
        l(a.g(), b.g()),
        l(a.b(), b.b()),
        l(a.a(), b.a()),
    )
}

/// Draws one line of text, truncated with an ellipsis at `max_width`.
pub fn paint_truncated(
    painter: &egui::Painter,
    left_center: Pos2,
    text: &str,
    font: FontId,
    color: Color32,
    max_width: f32,
) {
    use egui::text::{LayoutJob, TextFormat, TextWrapping};
    let mut job = LayoutJob::single_section(
        text.to_string(),
        TextFormat {
            font_id: font,
            color,
            ..Default::default()
        },
    );
    job.wrap = TextWrapping {
        max_width: max_width.max(24.0),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    let galley = painter.layout_job(job);
    painter.galley(
        Pos2::new(
            left_center.x,
            crate::components::align_text::galley_top(&galley, left_center.y),
        ),
        galley,
        color,
    );
}

pub fn apply(ctx: &egui::Context, mode: ThemeMode) {
    let pal = palette_for(mode);
    let mut visuals = if pal.is_dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    visuals.override_text_color = Some(pal.text);
    visuals.panel_fill = pal.bg;
    visuals.window_fill = pal.card;
    visuals.extreme_bg_color = pal.input_bg;
    visuals.faint_bg_color = pal.card;
    visuals.selection.bg_fill = pal.selected;
    visuals.selection.stroke = egui::Stroke::NONE;
    visuals.window_corner_radius = egui::CornerRadius::same(RADIUS_LG);
    visuals.menu_corner_radius = egui::CornerRadius::same(RADIUS_MD);

    // Scrollbar handle colors live in widget fg strokes; only the scrollbar reads them.
    let (thumb, thumb_hover, thumb_active) = if pal.is_dark {
        (
            Color32::from_rgb(0x3B, 0x40, 0x48),
            Color32::from_rgb(0x5A, 0x61, 0x6C),
            Color32::from_rgb(0x7B, 0x83, 0x8F),
        )
    } else {
        (
            Color32::from_rgb(0xC2, 0xC6, 0xCC),
            Color32::from_rgb(0x9C, 0xA2, 0xAB),
            Color32::from_rgb(0x7E, 0x85, 0x8F),
        )
    };
    let scroll_radius = egui::CornerRadius::same(5);
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, thumb);
    visuals.widgets.inactive.corner_radius = scroll_radius;
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, thumb_hover);
    visuals.widgets.hovered.corner_radius = scroll_radius;
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0, thumb_active);
    visuals.widgets.active.corner_radius = scroll_radius;
    ctx.set_visuals(visuals);

    // Overlay scrollbar: hidden at rest, thin on area hover, a full pill with a
    // faint track only while the bar itself is hovered or dragged.
    ctx.all_styles_mut(|style| {
        let scroll = &mut style.spacing.scroll;
        scroll.floating = true;
        scroll.bar_width = 10.0;
        scroll.floating_width = 4.0;
        scroll.floating_allocated_width = 0.0;
        scroll.handle_min_length = 36.0;
        scroll.bar_outer_margin = 3.0;
        scroll.bar_inner_margin = 2.0;
        scroll.foreground_color = true;
        scroll.dormant_handle_opacity = 0.0;
        scroll.active_handle_opacity = 0.65;
        scroll.interact_handle_opacity = 1.0;
        scroll.dormant_background_opacity = 0.0;
        scroll.active_background_opacity = 0.0;
        scroll.interact_background_opacity = 0.28;
    });
}
