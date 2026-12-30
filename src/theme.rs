//! Visual theme: palette, window metrics and the bridge that keeps
//! gpui-base's semantic tokens in sync with the Konserva palette.

use std::time::Duration;

use gpui::{App, Hsla, Rgba, Window, WindowBackgroundAppearance, rgb};
use gpui_base::{
    ScrollbarMode, ScrollbarMotion, ScrollbarStyles, ScrollbarTheme, Theme, ThemeAppearance,
};

use crate::model::ThemeMode;

pub const TITLE_BAR_HEIGHT: f32 = 32.0;
pub const STATUS_BAR_HEIGHT: f32 = 26.0;
pub const WINDOW_WIDTH: f32 = 560.0;
pub const WINDOW_HEIGHT: f32 = 720.0;
pub const WINDOW_MIN_WIDTH: f32 = 560.0;
pub const WINDOW_MIN_HEIGHT: f32 = 520.0;

// Konserva geometry: one soft scale shared by every surface.
// Small details 5 px, controls 8 px, panels 12 px; nested corners subtract the inset.
pub const RADIUS_SM: f32 = 5.0;
pub const RADIUS_MD: f32 = 8.0;
pub const RADIUS_LG: f32 = 12.0;

pub const FONT_UI: &str = "Segoe UI Variable Text";
pub const FONT_MONO: &str = "Consolas";

// ---------- Motion (Fluent / WinUI tokens) ----------
/// Page fade-in (Fluent 2 top-level navigation).
pub const MOTION_NORMAL: Duration = Duration::from_millis(150);
/// Dialog and popup enter (Fluent UI `durationGentle`).
pub const MOTION_GENTLE: Duration = Duration::from_millis(250);

/// Cubic ease-out (enter): fast start, soft landing.
pub fn ease_out(t: f32) -> f32 {
    let inv = 1.0 - t.clamp(0.0, 1.0);
    1.0 - inv * inv * inv
}

pub fn c(hex: u32) -> Hsla {
    Hsla::from(rgb(hex))
}

pub fn white(alpha: f32) -> Hsla {
    Hsla::from(rgb(0xFFFFFF)).opacity(alpha)
}

pub fn black(alpha: f32) -> Hsla {
    Hsla::from(rgb(0x000000)).opacity(alpha)
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub is_dark: bool,
    pub bg: Hsla,
    pub title_bar: Hsla,
    pub card: Hsla,
    pub card_hover: Hsla,
    pub border: Hsla,
    pub border_strong: Hsla,
    pub divider: Hsla,
    pub text: Hsla,
    pub text_secondary: Hsla,
    pub text_tertiary: Hsla,
    pub accent: Hsla,
    pub accent_hover: Hsla,
    pub accent_pressed: Hsla,
    pub on_accent: Hsla,
    /// Critical foreground (icons, inline messages).
    pub danger: Hsla,
    /// Critical button fill with white text.
    pub danger_fill: Hsla,
    pub danger_fill_hover: Hsla,
    pub success: Hsla,
    pub warning: Hsla,
    pub input_bg: Hsla,
    pub input_bg_hover: Hsla,
    /// Fill of standard (secondary) buttons at rest.
    pub control: Hsla,
    /// Selected segment fill on top of `control` track.
    pub control_selected: Hsla,
    pub hover: Hsla,
    pub pressed: Hsla,
    pub selected: Hsla,
    pub console_bg: Hsla,
    pub console_text: Hsla,
    pub popup_bg: Hsla,
    pub overlay: Hsla,
    pub status_gray: Hsla,
}

impl Palette {
    /// Konserva dark: deep neutral layers with Windows default blue as the
    /// fallback accent (the real accent comes from the system, see `apply_accent`).
    pub fn dark() -> Self {
        Self {
            is_dark: true,
            bg: c(0x181818),
            title_bar: c(0x181818),
            card: c(0x232323),
            card_hover: c(0x2C2C2C),
            border: white(34.0 / 255.0),
            border_strong: white(70.0 / 255.0),
            divider: white(18.0 / 255.0),
            text: c(0xFFFFFF),
            text_secondary: white(200.0 / 255.0),
            text_tertiary: white(140.0 / 255.0),
            accent: c(0x60CDFF),
            accent_hover: c(0x99EBFF),
            accent_pressed: c(0x42B8E8),
            on_accent: c(0x000000),
            danger: c(0xFF99A4),
            danger_fill: c(0xC42B1C),
            danger_fill_hover: c(0xD13A2D),
            success: c(0x6CCB5F),
            warning: c(0xF5C451),
            input_bg: c(0x2C2C2C),
            input_bg_hover: c(0x343434),
            control: white(16.0 / 255.0),
            control_selected: c(0x3D3D3D),
            hover: white(24.0 / 255.0),
            pressed: white(14.0 / 255.0),
            selected: hsla(0x60CDFF, 30.0 / 255.0),
            console_bg: c(0x141414),
            console_text: c(0xCCCCCC),
            popup_bg: c(0x242424),
            overlay: black(150.0 / 255.0),
            status_gray: white(110.0 / 255.0),
        }
    }

    /// Konserva light: soft neutral backdrop, white cards with Windows default
    /// blue as the fallback accent (the real accent comes from the system).
    pub fn light() -> Self {
        Self {
            is_dark: false,
            bg: c(0xF2F3F3),
            title_bar: c(0xF2F3F3),
            card: c(0xFFFFFF),
            card_hover: c(0xF7F9F8),
            border: black(50.0 / 255.0),
            border_strong: black(100.0 / 255.0),
            divider: black(18.0 / 255.0),
            text: c(0x1A1A1A),
            text_secondary: black(176.0 / 255.0),
            text_tertiary: black(138.0 / 255.0),
            accent: c(0x005FB8),
            accent_hover: c(0x1A6FC0),
            accent_pressed: c(0x004A91),
            on_accent: c(0xFFFFFF),
            danger: c(0xC42B1C),
            danger_fill: c(0xC42B1C),
            danger_fill_hover: c(0xD13A2D),
            success: c(0x0F7B0F),
            warning: c(0x9D5D00),
            input_bg: c(0xFFFFFF),
            input_bg_hover: c(0xF6F8F7),
            control: black(13.0 / 255.0),
            control_selected: c(0xFFFFFF),
            hover: black(15.0 / 255.0),
            pressed: black(9.0 / 255.0),
            selected: hsla(0x005FB8, 22.0 / 255.0),
            console_bg: c(0xFFFFFF),
            console_text: c(0x333333),
            popup_bg: c(0xFFFFFF),
            overlay: black(96.0 / 255.0),
            status_gray: black(130.0 / 255.0),
        }
    }

    /// Replaces the accent family with a system color. The shade is adjusted so
    /// accent text and icons keep at least 4.5:1 contrast on the surface of the
    /// active theme, and `on_accent` picks black or white for the best contrast.
    pub fn apply_accent(&mut self, source: (u8, u8, u8)) {
        let backdrop = if self.is_dark {
            (0x23, 0x23, 0x23)
        } else {
            (255, 255, 255)
        };
        let mut accent = source;
        for _ in 0..40 {
            if contrast(accent, backdrop) >= 4.5 {
                break;
            }
            accent = if self.is_dark {
                mix(accent, (255, 255, 255), 0.06)
            } else {
                mix(accent, (0, 0, 0), 0.06)
            };
        }
        let hover = mix(accent, (255, 255, 255), 0.14);
        let pressed = mix(accent, (0, 0, 0), 0.14);
        self.accent = rgb_hsla(accent);
        self.accent_hover = rgb_hsla(hover);
        self.accent_pressed = rgb_hsla(pressed);
        self.on_accent = if contrast((255, 255, 255), accent) >= contrast((0, 0, 0), accent) {
            c(0xFFFFFF)
        } else {
            c(0x0A0A0A)
        };
        self.selected = self.accent.opacity(if self.is_dark {
            30.0 / 255.0
        } else {
            22.0 / 255.0
        });
    }

    /// Hairline edge of elevated surfaces (dialogs, popups).
    pub fn edge(&self) -> Hsla {
        self.border.opacity(0.6)
    }

    /// Soft warning tint used behind inline notices.
    pub fn warning_soft(&self) -> Hsla {
        self.warning.opacity(0.12)
    }

    /// Accent tint used behind icons and badges.
    pub fn accent_soft(&self) -> Hsla {
        self.accent.opacity(if self.is_dark {
            0x26 as f32 / 255.0
        } else {
            0x1A as f32 / 255.0
        })
    }

    /// Danger tint used for destructive icon tiles.
    pub fn danger_soft(&self) -> Hsla {
        self.danger.opacity(if self.is_dark {
            0x26 as f32 / 255.0
        } else {
            0x1A as f32 / 255.0
        })
    }

    /// Surfaces for the Windows 11 Mica backdrop: the window background, title
    /// bar and status bar let the material show through. Panels above it are
    /// mostly neutral glass with only a light touch of the accent hue, so they
    /// sit on the Mica color without turning the whole window colorful.
    pub fn with_mica(mut self) -> Self {
        self.bg = gpui::transparent_black();
        self.title_bar = gpui::transparent_black();
        if self.is_dark {
            self.card = glass((255, 255, 255), self.accent, 0.35, 0.10);
            self.card_hover = glass((255, 255, 255), self.accent, 0.35, 0.16);
            self.border = glass((255, 255, 255), self.accent, 0.45, 0.17);
            self.border_strong = glass((255, 255, 255), self.accent, 0.50, 0.36);
            self.divider = white(16.0 / 255.0);
            self.input_bg = black(52.0 / 255.0);
            self.input_bg_hover = glass((255, 255, 255), self.accent, 0.12, 0.035);
            self.control = glass((255, 255, 255), self.accent, 0.35, 0.08);
            self.control_selected = glass((255, 255, 255), self.accent, 0.35, 0.17);
            self.hover = white(26.0 / 255.0);
            self.pressed = white(14.0 / 255.0);
            self.popup_bg = tinted((0x20, 0x20, 0x20), self.accent, 0.03);
            self.console_bg = black(64.0 / 255.0);
            self.overlay = black(150.0 / 255.0);
        } else {
            self.card = glass((255, 255, 255), self.accent, 0.10, 0.80);
            self.card_hover = glass((255, 255, 255), self.accent, 0.10, 0.93);
            self.border = glass((0, 0, 0), self.accent, 0.35, 0.16);
            self.border_strong = glass((0, 0, 0), self.accent, 0.40, 0.40);
            self.divider = black(16.0 / 255.0);
            self.input_bg = white(184.0 / 255.0);
            self.input_bg_hover = white(235.0 / 255.0);
            self.control = glass((0, 0, 0), self.accent, 0.30, 0.07);
            self.control_selected = white(240.0 / 255.0);
            self.hover = black(15.0 / 255.0);
            self.pressed = black(9.0 / 255.0);
            self.popup_bg = tinted((0xF5, 0xF4, 0xF3), self.accent, 0.025);
            self.console_bg = self.card;
            self.overlay = black(80.0 / 255.0);
        }
        self
    }
}

fn hsla(hex: u32, alpha: f32) -> Hsla {
    Hsla::from(rgb(hex)).opacity(alpha)
}

pub fn palette_for(mode: ThemeMode, mica: bool) -> Palette {
    let mut pal = match mode {
        ThemeMode::Dark => Palette::dark(),
        ThemeMode::Light => Palette::light(),
        ThemeMode::System => {
            if system_is_dark() {
                Palette::dark()
            } else {
                Palette::light()
            }
        }
    };
    if let Some(accent) = system_accent_rgb() {
        pal.apply_accent(accent);
    }
    if mica { pal.with_mica() } else { pal }
}

/// Reads the current Windows accent color. Windows 11 26H2 does not keep
/// `DWM\AccentColor` in sync with automatic accent selection, so prefer the
/// Explorer accent palette (index 3 is the base accent) and keep DWM as fallback.
pub fn system_accent_rgb() -> Option<(u8, u8, u8)> {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Registry::{
            HKEY_CURRENT_USER, RRF_RT_REG_BINARY, RRF_RT_REG_DWORD, RegGetValueW,
        };
        let accent_key: Vec<u16> =
            "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Accent\0"
                .encode_utf16()
                .collect();
        let palette_name: Vec<u16> = "AccentPalette\0".encode_utf16().collect();
        let mut palette = [0u8; 32];
        let mut size = palette.len() as u32;
        let status = RegGetValueW(
            HKEY_CURRENT_USER,
            accent_key.as_ptr(),
            palette_name.as_ptr(),
            RRF_RT_REG_BINARY,
            std::ptr::null_mut(),
            palette.as_mut_ptr() as *mut std::ffi::c_void,
            &mut size,
        );
        if status == 0 && size >= 16 {
            let r = palette[12];
            let g = palette[13];
            let b = palette[14];
            if r != 0 || g != 0 || b != 0 {
                return Some((r, g, b));
            }
        }

        let menu_name: Vec<u16> = "AccentColorMenu\0".encode_utf16().collect();
        let mut menu: u32 = 0;
        let mut menu_size = std::mem::size_of::<u32>() as u32;
        let status = RegGetValueW(
            HKEY_CURRENT_USER,
            accent_key.as_ptr(),
            menu_name.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            &mut menu as *mut u32 as *mut std::ffi::c_void,
            &mut menu_size,
        );
        if status == 0 && menu != 0 {
            let r = (menu & 0xFF) as u8;
            let g = ((menu >> 8) & 0xFF) as u8;
            let b = ((menu >> 16) & 0xFF) as u8;
            return Some((r, g, b));
        }

        let subkey: Vec<u16> = "Software\\Microsoft\\Windows\\DWM\0"
            .encode_utf16()
            .collect();
        let value: Vec<u16> = "AccentColor\0".encode_utf16().collect();
        let mut data: u32 = 0;
        let mut size = std::mem::size_of::<u32>() as u32;
        let status = RegGetValueW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            &mut data as *mut u32 as *mut std::ffi::c_void,
            &mut size,
        );
        if status == 0 && data != 0 {
            let r = (data & 0xFF) as u8;
            let g = ((data >> 8) & 0xFF) as u8;
            let b = ((data >> 16) & 0xFF) as u8;
            return Some((r, g, b));
        }
    }
    None
}

fn rgb_hsla(rgb: (u8, u8, u8)) -> Hsla {
    let hex = ((rgb.0 as u32) << 16) | ((rgb.1 as u32) << 8) | rgb.2 as u32;
    c(hex)
}

fn mix(a: (u8, u8, u8), b: (u8, u8, u8), t: f32) -> (u8, u8, u8) {
    let mix_one = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * t).round() as u8 };
    (mix_one(a.0, b.0), mix_one(a.1, b.1), mix_one(a.2, b.2))
}

/// Opaque color: `base` (sRGB bytes) blended toward the hue of `tint`.
fn tinted(base: (u8, u8, u8), tint: Hsla, t: f32) -> Hsla {
    rgb_hsla(mix(base, tint_rgb(tint), t))
}

/// Translucent glass over Mica: `base` pulled part of the way toward the
/// accent hue (so the tint stays light), then drawn at `alpha`.
fn glass(base: (u8, u8, u8), tint: Hsla, tint_amount: f32, alpha: f32) -> Hsla {
    rgb_hsla(mix(base, tint_rgb(tint), tint_amount)).opacity(alpha)
}

fn tint_rgb(tint: Hsla) -> (u8, u8, u8) {
    let rgba = Rgba::from(tint);
    let to_u8 = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    (to_u8(rgba.r), to_u8(rgba.g), to_u8(rgba.b))
}

fn channel_linear(value: u8) -> f32 {
    let v = value as f32 / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn luminance(rgb: (u8, u8, u8)) -> f32 {
    0.2126 * channel_linear(rgb.0) + 0.7152 * channel_linear(rgb.1) + 0.0722 * channel_linear(rgb.2)
}

fn contrast(a: (u8, u8, u8), b: (u8, u8, u8)) -> f32 {
    let la = luminance(a);
    let lb = luminance(b);
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Windows build number from the registry, cached for the process lifetime.
pub fn windows_build() -> Option<u32> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Registry::{
            HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RRF_SUBKEY_WOW6464KEY, RegGetValueW,
        };
        static BUILD: std::sync::OnceLock<Option<u32>> = std::sync::OnceLock::new();
        *BUILD.get_or_init(|| {
            let subkey: Vec<u16> = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\0"
                .encode_utf16()
                .collect();
            let value: Vec<u16> = "CurrentBuildNumber\0".encode_utf16().collect();
            let mut buf = [0u16; 32];
            let mut size = (buf.len() * std::mem::size_of::<u16>()) as u32;
            let status = unsafe {
                RegGetValueW(
                    HKEY_LOCAL_MACHINE,
                    subkey.as_ptr(),
                    value.as_ptr(),
                    RRF_RT_REG_SZ | RRF_SUBKEY_WOW6464KEY,
                    std::ptr::null_mut(),
                    buf.as_mut_ptr() as *mut std::ffi::c_void,
                    &mut size,
                )
            };
            if status == 0 {
                let len = (size as usize / 2).saturating_sub(1);
                let text = String::from_utf16_lossy(&buf[..len]);
                return text.trim().parse::<u32>().ok();
            }
            None
        })
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// True when the DWM SystemBackdrop API (Windows 11 22H2, build 22621+) exists.
pub fn mica_supported() -> bool {
    windows_build().is_some_and(|build| build >= 22621)
}

/// Tells DWM whether the window frame and backdrop use the dark variant.
pub fn set_dwm_dark(window: &Window, dark: bool) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Graphics::Dwm::{
            DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute,
        };
        let hwnd = crate::pickers::hwnd(window);
        if hwnd.is_null() {
            return;
        }
        let value: i32 = if dark { 1 } else { 0 };
        unsafe {
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
                &value as *const i32 as *const std::ffi::c_void,
                std::mem::size_of::<i32>() as u32,
            );
        }
    }
    let _ = (window, dark);
}

/// Enables the Windows 11 Mica backdrop on the window. Returns false when the
/// system does not support it; the caller then keeps the opaque palette.
pub fn enable_mica(window: &Window, dark: bool) -> bool {
    if !mica_supported() {
        return false;
    }
    window.set_background_appearance(WindowBackgroundAppearance::MicaBackdrop);
    set_dwm_dark(window, dark);
    true
}

/// Reads the Windows `AppsUseLightTheme` preference (0 means dark).
pub fn system_is_dark() -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Registry::{
            HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW,
        };
        let subkey: Vec<u16> =
            "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\0"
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

/// Pushes the palette into gpui-base's global theme tokens, so base controls
/// (inputs, selection, focus rings, scrollbars) follow the active theme.
pub fn sync_base_theme(cx: &mut App, pal: &Palette) {
    let theme = Theme::global_mut(cx);
    theme.appearance = if pal.is_dark {
        ThemeAppearance::Dark
    } else {
        ThemeAppearance::Light
    };
    let colors = &mut theme.tokens.colors;
    colors.background = pal.bg;
    colors.foreground = pal.text;
    colors.surface = pal.card;
    colors.surface_foreground = pal.text;
    colors.primary = pal.accent;
    colors.primary_foreground = pal.on_accent;
    colors.secondary = pal.control;
    colors.secondary_foreground = pal.text;
    colors.muted = pal.control;
    colors.muted_foreground = pal.text_tertiary;
    colors.accent = pal.hover;
    colors.accent_foreground = pal.text;
    colors.destructive = pal.danger_fill;
    colors.destructive_foreground = c(0xFFFFFF);
    colors.border = pal.border;
    colors.input = pal.border;
    colors.ring = pal.accent;
    colors.selection = pal.selected;
    theme.tokens.radius.sm = gpui::px(RADIUS_SM);
    theme.tokens.radius.md = gpui::px(RADIUS_MD);
    theme.tokens.radius.lg = gpui::px(RADIUS_LG);
    let thumb_hover_bg = pal.text_secondary;
    let thumb_bg = pal.text_tertiary.opacity(0.7);
    let styles = ScrollbarStyles::default()
        .track(|t| t.bg(gpui::transparent_black()).width(gpui::px(8.0)))
        .thumb(move |t| {
            t.bg(thumb_bg)
                .width(gpui::px(4.0))
                .inset(gpui::px(0.0))
                .radius(gpui::px(2.0))
        })
        .thumb_hover(move |t| {
            t.bg(thumb_hover_bg)
                .width(gpui::px(6.0))
                .inset(gpui::px(0.0))
                .radius(gpui::px(3.0))
        })
        .thumb_active(move |t| {
            t.bg(thumb_hover_bg)
                .width(gpui::px(6.0))
                .inset(gpui::px(0.0))
                .radius(gpui::px(3.0))
        });
    // Dynamic scrollbars: fade out after idle, grow the thumb while hovered.
    theme.scrollbar = ScrollbarTheme::new()
        .with_mode(ScrollbarMode::Scrolling)
        .with_motion(
            ScrollbarMotion::default()
                .with_idle(Duration::from_millis(1200))
                .with_enter(Duration::from_millis(120))
                .with_exit(Duration::from_millis(220))
                .with_expand(Duration::from_millis(160)),
        )
        .with_styles(styles);
}
