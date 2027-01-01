//! Icons: vector glyphs rendered from embedded SVG data (24 px grid, Lucide
//! style) and Windows caption glyphs from the system icon font.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use gpui::{Div, Hsla, IntoElement, ParentElement as _, Styled as _, px, svg};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icon {
    Play,
    Stop,
    Folder,
    Trash,
    Gear,
    Back,
    ChevronRight,
    ChevronDown,
    Plus,
    Search,
    Server,
    Cpu,
    Memory,
    Check,
    Warning,
    Refresh,
    Reset,
    Save,
    Copy,
    Close,
    Terminal,
    Cube,
    Plug,
    Download,
    Info,
    ArrowUp,
    ToggleAll,
    App,
}

/// Window caption buttons rendered as glyphs from the Windows icon font.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CaptionIcon {
    Minimize,
    Maximize,
    Restore,
    Close,
}

/// Wraps a 24 px stroke icon body into a full SVG document.
macro_rules! stroke {
    ($body:literal) => {
        concat!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">"##,
            $body,
            "</svg>"
        )
        .as_bytes()
    };
}

/// Wraps a 24 px filled icon body into a full SVG document.
macro_rules! filled {
    ($body:literal) => {
        concat!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#000" stroke="none">"##,
            $body,
            "</svg>"
        )
        .as_bytes()
    };
}

fn svg_data(icon: Icon) -> &'static [u8] {
    match icon {
        Icon::Play => filled!(
            r##"<path d="M7 4.5v15l12-7.5z" stroke="#000" stroke-width="2" stroke-linejoin="round"/>"##
        ),
        Icon::Stop => filled!(r#"<rect x="6" y="6" width="12" height="12" rx="2"/>"#),
        Icon::Folder => stroke!(
            r#"<path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"/>"#
        ),
        Icon::Trash => stroke!(
            r#"<path d="M3 6h18"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/><path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/><line x1="10" y1="11" x2="10" y2="17"/><line x1="14" y1="11" x2="14" y2="17"/>"#
        ),
        Icon::Gear => stroke!(
            r#"<path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z"/><circle cx="12" cy="12" r="3"/>"#
        ),
        Icon::Back => stroke!(r#"<path d="m15 18-6-6 6-6"/>"#),
        Icon::ChevronRight => stroke!(r#"<path d="m9 18 6-6-6-6"/>"#),
        Icon::ChevronDown => stroke!(r#"<path d="m6 9 6 6 6-6"/>"#),
        Icon::Plus => stroke!(r#"<path d="M5 12h14"/><path d="M12 5v14"/>"#),
        Icon::Search => stroke!(
            r#"<circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/>"#
        ),
        Icon::Server => stroke!(
            r#"<rect x="2" y="3" width="20" height="8" rx="2"/><rect x="2" y="13" width="20" height="8" rx="2"/><line x1="6" y1="7" x2="6.01" y2="7"/><line x1="6" y1="17" x2="6.01" y2="17"/>"#
        ),
        Icon::Cpu => stroke!(
            r#"<rect x="6" y="6" width="12" height="12" rx="2"/><path d="M9 2v4M15 2v4M9 18v4M15 18v4M2 9h4M2 15h4M18 9h4M18 15h4"/>"#
        ),
        Icon::Memory => stroke!(
            r#"<rect x="4" y="4" width="16" height="16" rx="2"/><rect x="9" y="9" width="6" height="6"/><path d="M15 2v2"/><path d="M15 20v2"/><path d="M2 15h2"/><path d="M2 9h2"/><path d="M20 15h2"/><path d="M20 9h2"/><path d="M9 2v2"/><path d="M9 20v2"/>"#
        ),
        Icon::Check => stroke!(r#"<path d="M20 6 9 17l-5-5"/>"#),
        Icon::Warning => stroke!(
            r#"<path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3"/><path d="M12 9v4"/><path d="M12 17h.01"/>"#
        ),
        Icon::Refresh => stroke!(
            r#"<path d="M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/>"#
        ),
        Icon::Reset => stroke!(
            r#"<path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/>"#
        ),
        Icon::Save => stroke!(
            r#"<path d="M15.2 3a2 2 0 0 1 1.4.6l3.8 3.8a2 2 0 0 1 .6 1.4V19a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z"/><path d="M17 21v-7a1 1 0 0 0-1-1H8a1 1 0 0 0-1 1v7"/><path d="M7 3v4a1 1 0 0 0 1 1h7"/>"#
        ),
        Icon::Copy => stroke!(
            r#"<rect width="14" height="14" x="8" y="8" rx="2" ry="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/>"#
        ),
        Icon::Close => stroke!(r#"<path d="M18 6 6 18"/><path d="m6 6 12 12"/>"#),
        Icon::Terminal => stroke!(r#"<path d="m4 17 6-6-6-6"/><path d="M12 19h8"/>"#),
        Icon::Cube => stroke!(
            r#"<path d="M21 8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16Z"/><path d="m3.3 7 8.7 5 8.7-5"/><path d="M12 22V12"/>"#
        ),
        Icon::Plug => stroke!(
            r#"<path d="M12 22v-5"/><path d="M9 8V2"/><path d="M15 8V2"/><path d="M18 8v5a4 4 0 0 1-4 4h-4a4 4 0 0 1-4-4V8Z"/>"#
        ),
        Icon::Download => stroke!(
            r#"<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/>"#
        ),
        Icon::Info => stroke!(
            r#"<circle cx="12" cy="12" r="10"/><path d="M12 16v-4"/><path d="M12 8h.01"/>"#
        ),
        Icon::ArrowUp => stroke!(r#"<path d="m5 12 7-7 7 7"/><path d="M12 19V5"/>"#),
        Icon::ToggleAll => stroke!(
            r#"<path d="m3 17 2 2 4-4"/><path d="m3 7 2 2 4-4"/><path d="M13 6h8"/><path d="M13 12h8"/><path d="M13 18h8"/>"#
        ),
        Icon::App => concat!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512">"##,
            r##"<path fill="#000" d="M61 204.619c0-8.468 9.167-13.76 16.5-9.526l32.5 18.763v126.456a13 13 0 0 0 6.519 11.269l114.16 65.654v43.171c0 8.468-9.167 13.761-16.5 9.527L66.5 384.67a11 11 0 0 1-5.5-9.526zm373.179-9.526c7.333-4.234 16.5 1.058 16.5 9.526v170.525c0 3.929-2.097 7.561-5.5 9.526L297.5 469.933c-7.333 4.233-16.5-1.059-16.5-9.527v-44.135l112.481-64.69A13 13 0 0 0 400 340.312V214.825zm-150.16 265.88q.007.11.018.217a9 9 0 0 1-.032-.497zm109.482-283.695A13 13 0 0 1 400 188.535v26.29l-113.5 65.53a11 11 0 0 0-5.5 9.527v126.389l-19.519 11.225a13 13 0 0 1-12.962 0l-17.84-10.261V289.882c0-3.93-2.097-7.562-5.5-9.527L110 213.856v-25.321c0-4.644 2.478-8.934 6.499-11.257l19.769-11.416 112.911 65.19a11 11 0 0 0 11 0l113.231-65.375zm-138.583 83.937-140.675-80.621-2.486 4.338 140.661 80.612v162.219h5V265.546l140.824-80.613-2.484-4.34zm181.265-63.793a8 8 0 0 0-.504.268l.251-.138q.126-.068.253-.13m6.357-.276q.118.046.234.095za6 6 0 0 0-.237-.087zM397 188.535l-.005-.323-.008-.141q.012.231.013.464M249.179 41.473a11 11 0 0 1 11 0l147.678 85.263c7.334 4.234 7.334 14.819 0 19.053l-34.447 19.888-111.909-64.624a13 13 0 0 0-13.002 0l-112.231 64.809-34.768-20.073c-7.333-4.234-7.333-14.819 0-19.053z"/>"##,
            "</svg>"
        )
        .as_bytes(),
    }
}

fn svg_data_with_width(icon: Icon, width: f32) -> &'static [u8] {
    let base = svg_data(icon);
    let needle = b"stroke-width=\"2\"";
    if (width - 2.0).abs() < 0.005 || !base.windows(needle.len()).any(|w| w == needle) {
        return base;
    }
    let key = (icon, width.to_bits());
    type WidthCache = Mutex<HashMap<(Icon, u32), &'static [u8]>>;
    static CACHE: OnceLock<WidthCache> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = cache
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(data) = guard.get(&key) {
        return data;
    }
    let text = String::from_utf8_lossy(base).replace(
        "stroke-width=\"2\"",
        &format!("stroke-width=\"{width:.2}\""),
    );
    let leaked: &'static [u8] = Vec::leak(text.into_bytes());
    guard.insert(key, leaked);
    leaked
}

/// Draws a vector icon inside a square box of `size` pixels, tinted with `color`.
pub fn icon(icon: Icon, size: f32, color: Hsla, width: f32) -> impl IntoElement {
    svg()
        .data(svg_data_with_width(icon, width))
        .size(px(size))
        .flex_none()
        .text_color(color)
}

/// Segoe Fluent Icons on Windows 11, Segoe MDL2 Assets on Windows 10.
fn caption_font() -> &'static str {
    if crate::theme::windows_build().is_some_and(|build| build >= 22000) {
        "Segoe Fluent Icons"
    } else {
        "Segoe MDL2 Assets"
    }
}

/// Draws a caption button glyph with the platform icon font.
pub fn caption(icon: CaptionIcon, size: f32, color: Hsla) -> Div {
    let glyph = match icon {
        CaptionIcon::Minimize => '\u{E921}',
        CaptionIcon::Maximize => '\u{E922}',
        CaptionIcon::Restore => '\u{E923}',
        CaptionIcon::Close => '\u{E8BB}',
    };
    gpui::div()
        .size(px(size))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .font_family(caption_font())
        .text_size(px(size))
        .line_height(px(size))
        .text_color(color)
        .child(glyph.to_string())
}
