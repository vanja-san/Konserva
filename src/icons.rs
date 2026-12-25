use egui::{Color32, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
    Sort,
    Filter,
    Server,
    Clock,
    Memory,
    Check,
    Warning,
    Refresh,
    Save,
    Close,
    Min,
    Max,
    WindowMin,
    WindowMax,
    WindowClose,
    Terminal,
    Cube,
    Plug,
    File,
    List,
    Edit,
    Download,
    Info,
    Java,
    ArrowUp,
    ToggleAll,
}

fn pt(rect: Rect, x: f32, y: f32) -> Pos2 {
    Pos2::new(rect.left() + rect.width() * x, rect.top() + rect.height() * y)
}

fn stroke(color: Color32, width: f32) -> Stroke {
    Stroke::new(width, color)
}

fn polyline(painter: &Painter, rect: Rect, pts: &[(f32, f32)], color: Color32, width: f32) {
    let points: Vec<Pos2> = pts.iter().map(|&(x, y)| pt(rect, x, y)).collect();
    painter.add(egui::Shape::line(points, stroke(color, width)));
}

fn closed(painter: &Painter, rect: Rect, pts: &[(f32, f32)], color: Color32, width: f32) {
    let mut points: Vec<Pos2> = pts.iter().map(|&(x, y)| pt(rect, x, y)).collect();
    if let Some(first) = points.first().copied() {
        points.push(first);
    }
    painter.add(egui::Shape::line(points, stroke(color, width)));
}

fn circle(painter: &Painter, rect: Rect, cx: f32, cy: f32, r: f32, color: Color32, width: f32, fill: bool) {
    let center = pt(rect, cx, cy);
    let radius = rect.width().min(rect.height()) * r;
    if fill {
        painter.circle_filled(center, radius, color);
    } else {
        painter.circle_stroke(center, radius, stroke(color, width));
    }
}

fn line(painter: &Painter, rect: Rect, a: (f32, f32), b: (f32, f32), color: Color32, width: f32) {
    painter.line_segment([pt(rect, a.0, a.1), pt(rect, b.0, b.1)], stroke(color, width));
}

/// Draws a vector icon inside `rect`; the icon is centered and scaled to fit.
pub fn draw(painter: &Painter, rect: Rect, icon: Icon, color: Color32, width: f32) {
    let side = rect.width().min(rect.height());
    let center = rect.center();
    let r = Rect::from_center_size(center, Vec2::splat(side));
    match icon {
        Icon::Play => {
            let pts = [(0.32, 0.20), (0.80, 0.50), (0.32, 0.80)];
            let shape = egui::Shape::convex_polygon(
                pts.iter().map(|&(x, y)| pt(r, x, y)).collect(),
                color,
                Stroke::NONE,
            );
            painter.add(shape);
        }
        Icon::Stop => {
            let sq = Rect::from_min_max(pt(r, 0.26, 0.26), pt(r, 0.74, 0.74));
            painter.rect_filled(sq, 1.5, color);
        }
        Icon::Folder => {
            closed(
                painter,
                r,
                &[
                    (0.12, 0.28),
                    (0.42, 0.28),
                    (0.50, 0.38),
                    (0.88, 0.38),
                    (0.88, 0.78),
                    (0.12, 0.78),
                ],
                color,
                width,
            );
        }
        Icon::Trash => {
            line(painter, r, (0.18, 0.28), (0.82, 0.28), color, width);
            line(painter, r, (0.38, 0.18), (0.62, 0.18), color, width);
            closed(
                painter,
                r,
                &[(0.26, 0.28), (0.30, 0.84), (0.70, 0.84), (0.74, 0.28)],
                color,
                width,
            );
            line(painter, r, (0.43, 0.42), (0.43, 0.70), color, width);
            line(painter, r, (0.57, 0.42), (0.57, 0.70), color, width);
        }
        Icon::Gear => {
            circle(painter, r, 0.5, 0.5, 0.20, color, width, false);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                let (s, c) = a.sin_cos();
                line(
                    painter,
                    r,
                    (0.5 + c * 0.30, 0.5 + s * 0.30),
                    (0.5 + c * 0.42, 0.5 + s * 0.42),
                    color,
                    width * 1.3,
                );
            }
        }
        Icon::Back => {
            polyline(painter, r, &[(0.62, 0.20), (0.30, 0.50), (0.62, 0.80)], color, width);
        }
        Icon::ChevronRight => {
            polyline(painter, r, &[(0.38, 0.22), (0.66, 0.50), (0.38, 0.78)], color, width);
        }
        Icon::ChevronDown => {
            polyline(painter, r, &[(0.22, 0.38), (0.50, 0.66), (0.78, 0.38)], color, width);
        }
        Icon::Plus => {
            line(painter, r, (0.5, 0.18), (0.5, 0.82), color, width);
            line(painter, r, (0.18, 0.5), (0.82, 0.5), color, width);
        }
        Icon::Search => {
            circle(painter, r, 0.44, 0.44, 0.26, color, width, false);
            line(painter, r, (0.63, 0.63), (0.84, 0.84), color, width);
        }
        Icon::Sort => {
            line(painter, r, (0.18, 0.30), (0.82, 0.30), color, width);
            line(painter, r, (0.18, 0.52), (0.64, 0.52), color, width);
            line(painter, r, (0.18, 0.74), (0.46, 0.74), color, width);
        }
        Icon::Filter => {
            closed(
                painter,
                r,
                &[(0.14, 0.22), (0.86, 0.22), (0.58, 0.54), (0.58, 0.80), (0.42, 0.72), (0.42, 0.54)],
                color,
                width,
            );
        }
        Icon::Server => {
            for y in [0.16_f32, 0.56_f32] {
                let box_rect = Rect::from_min_max(pt(r, 0.14, y), pt(r, 0.86, y + 0.28));
                painter.rect_stroke(box_rect, 2.0, stroke(color, width), StrokeKind::Inside);
                circle(painter, r, 0.26, y + 0.14, 0.045, color, width, true);
                line(painter, r, (0.40, y + 0.14), (0.74, y + 0.14), color, width);
            }
        }
        Icon::Clock => {
            circle(painter, r, 0.5, 0.5, 0.36, color, width, false);
            polyline(painter, r, &[(0.5, 0.28), (0.5, 0.5), (0.68, 0.60)], color, width);
        }
        Icon::Memory => {
            let chip = Rect::from_min_max(pt(r, 0.28, 0.28), pt(r, 0.72, 0.72));
            painter.rect_stroke(chip, 2.0, stroke(color, width), StrokeKind::Inside);
            for t in [0.38_f32, 0.5, 0.62] {
                line(painter, r, (t, 0.12), (t, 0.28), color, width);
                line(painter, r, (t, 0.72), (t, 0.88), color, width);
                line(painter, r, (0.12, t), (0.28, t), color, width);
                line(painter, r, (0.72, t), (0.88, t), color, width);
            }
        }
        Icon::Check => {
            polyline(painter, r, &[(0.16, 0.52), (0.40, 0.76), (0.84, 0.24)], color, width);
        }
        Icon::Warning => {
            closed(
                painter,
                r,
                &[(0.5, 0.12), (0.90, 0.84), (0.10, 0.84)],
                color,
                width,
            );
            line(painter, r, (0.5, 0.38), (0.5, 0.60), color, width);
            circle(painter, r, 0.5, 0.72, 0.045, color, width, true);
        }
        Icon::Refresh => {
            let pts: Vec<Pos2> = (0..=22)
                .map(|i| {
                    let a = -0.6 + i as f32 * (std::f32::consts::TAU * 0.82) / 22.0;
                    let (s, c) = a.sin_cos();
                    pt(r, 0.5 + c * 0.34, 0.5 + s * 0.34)
                })
                .collect();
            painter.add(egui::Shape::line(pts, stroke(color, width)));
            polyline(painter, r, &[(0.62, 0.10), (0.80, 0.28), (0.58, 0.34)], color, width);
        }
        Icon::Save => {
            closed(
                painter,
                r,
                &[
                    (0.16, 0.16),
                    (0.68, 0.16),
                    (0.84, 0.32),
                    (0.84, 0.84),
                    (0.16, 0.84),
                ],
                color,
                width,
            );
            let slot = Rect::from_min_max(pt(r, 0.30, 0.16), pt(r, 0.66, 0.40));
            painter.rect_stroke(slot, 1.0, stroke(color, width), StrokeKind::Inside);
            let label = Rect::from_min_max(pt(r, 0.30, 0.56), pt(r, 0.70, 0.84));
            painter.rect_stroke(label, 1.0, stroke(color, width), StrokeKind::Inside);
        }
        Icon::Close => {
            line(painter, r, (0.22, 0.22), (0.78, 0.78), color, width);
            line(painter, r, (0.78, 0.22), (0.22, 0.78), color, width);
        }
        Icon::Min => {
            line(painter, r, (0.20, 0.50), (0.80, 0.50), color, width);
        }
        Icon::Max => {
            let sq = Rect::from_min_max(pt(r, 0.20, 0.20), pt(r, 0.80, 0.80));
            painter.rect_stroke(sq, 1.0, stroke(color, width), StrokeKind::Inside);
        }
        // Caption glyphs in the Windows 11 style: 10 px box, 1 px strokes.
        Icon::WindowMin => {
            line(painter, r, (0.0, 0.5), (1.0, 0.5), color, width);
        }
        Icon::WindowMax => {
            let sq = Rect::from_min_max(pt(r, 0.0, 0.0), pt(r, 1.0, 1.0));
            painter.rect_stroke(sq, 0.0, stroke(color, width), StrokeKind::Inside);
        }
        Icon::WindowClose => {
            line(painter, r, (0.0, 0.0), (1.0, 1.0), color, width);
            line(painter, r, (1.0, 0.0), (0.0, 1.0), color, width);
        }
        Icon::Terminal => {
            let sq = Rect::from_min_max(pt(r, 0.12, 0.18), pt(r, 0.88, 0.82));
            painter.rect_stroke(sq, 2.0, stroke(color, width), StrokeKind::Inside);
            polyline(painter, r, &[(0.26, 0.36), (0.42, 0.50), (0.26, 0.64)], color, width);
            line(painter, r, (0.50, 0.64), (0.72, 0.64), color, width);
        }
        Icon::Cube => {
            let top = [(0.5, 0.12), (0.86, 0.32), (0.5, 0.52), (0.14, 0.32)];
            closed(painter, r, &top, color, width);
            polyline(painter, r, &[(0.14, 0.32), (0.14, 0.68), (0.5, 0.88), (0.86, 0.68), (0.86, 0.32)], color, width);
            line(painter, r, (0.5, 0.52), (0.5, 0.88), color, width);
        }
        Icon::Plug => {
            line(painter, r, (0.38, 0.14), (0.38, 0.34), color, width);
            line(painter, r, (0.62, 0.14), (0.62, 0.34), color, width);
            closed(
                painter,
                r,
                &[(0.26, 0.34), (0.74, 0.34), (0.74, 0.56), (0.5, 0.70), (0.26, 0.56)],
                color,
                width,
            );
            line(painter, r, (0.5, 0.70), (0.5, 0.88), color, width);
        }
        Icon::File => {
            closed(
                painter,
                r,
                &[
                    (0.24, 0.12),
                    (0.58, 0.12),
                    (0.78, 0.32),
                    (0.78, 0.88),
                    (0.24, 0.88),
                ],
                color,
                width,
            );
            polyline(painter, r, &[(0.58, 0.12), (0.58, 0.32), (0.78, 0.32)], color, width);
        }
        Icon::List => {
            for y in [0.26_f32, 0.50, 0.74] {
                circle(painter, r, 0.20, y, 0.045, color, width, true);
                line(painter, r, (0.34, y), (0.84, y), color, width);
            }
        }
        Icon::Edit => {
            closed(
                painter,
                r,
                &[(0.20, 0.80), (0.24, 0.60), (0.66, 0.18), (0.82, 0.34), (0.40, 0.76)],
                color,
                width,
            );
            line(painter, r, (0.56, 0.28), (0.72, 0.44), color, width);
        }
        Icon::Download => {
            line(painter, r, (0.50, 0.14), (0.50, 0.64), color, width);
            polyline(painter, r, &[(0.30, 0.46), (0.50, 0.66), (0.70, 0.46)], color, width);
            polyline(painter, r, &[(0.16, 0.68), (0.16, 0.86), (0.84, 0.86), (0.84, 0.68)], color, width);
        }
        Icon::Info => {
            circle(painter, r, 0.5, 0.5, 0.38, color, width, false);
            line(painter, r, (0.5, 0.44), (0.5, 0.70), color, width);
            circle(painter, r, 0.5, 0.30, 0.045, color, width, true);
        }
        Icon::Java => {
            // Stylised coffee cup.
            closed(
                painter,
                r,
                &[(0.24, 0.46), (0.76, 0.46), (0.68, 0.78), (0.32, 0.78)],
                color,
                width,
            );
            polyline(painter, r, &[(0.76, 0.52), (0.88, 0.56), (0.84, 0.70), (0.72, 0.70)], color, width);
            polyline(painter, r, &[(0.36, 0.36), (0.40, 0.24), (0.34, 0.14)], color, width);
            polyline(painter, r, &[(0.56, 0.36), (0.60, 0.24), (0.54, 0.14)], color, width);
        }
        Icon::ArrowUp => {
            line(painter, r, (0.50, 0.84), (0.50, 0.18), color, width);
            polyline(painter, r, &[(0.26, 0.42), (0.50, 0.18), (0.74, 0.42)], color, width);
        }
        Icon::ToggleAll => {
            for y in [0.16_f32, 0.56_f32] {
                let box_rect = Rect::from_min_max(pt(r, 0.12, y), pt(r, 0.42, y + 0.28));
                painter.rect_stroke(box_rect, 1.5, stroke(color, width), StrokeKind::Inside);
                polyline(
                    painter,
                    r,
                    &[(0.18, y + 0.14), (0.25, y + 0.21), (0.36, y + 0.07)],
                    color,
                    width,
                );
                line(painter, r, (0.56, y + 0.14), (0.88, y + 0.14), color, width);
            }
        }
    }
}
