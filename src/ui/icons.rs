//! Vector icons drawn with the painter so they stay visible on Windows
//! without depending on a symbol font.

use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2};

#[derive(Clone, Copy)]
pub enum Icon {
    Play,
    Pause,
    Stop,
    Open,
    Previous,
    Next,
    Volume,
    Muted,
    Layers,
    Monitor,
    Standby,
    Loop,
    OnAir,
    Fullscreen,
}

pub fn paint_icon(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height());
    match icon {
        Icon::Play => {
            let left = c.x - s * 0.22;
            let right = c.x + s * 0.28;
            let top = c.y - s * 0.30;
            let bot = c.y + s * 0.30;
            painter.add(Shape::convex_polygon(
                vec![
                    Pos2::new(left, top),
                    Pos2::new(right, c.y),
                    Pos2::new(left, bot),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Pause => {
            let w = s * 0.14;
            let h = s * 0.58;
            let gap = s * 0.12;
            for dx in [-(gap + w), gap] {
                let bar = Rect::from_min_size(
                    Pos2::new(c.x + dx, c.y - h / 2.0),
                    Vec2::new(w, h),
                );
                painter.rect_filled(bar, 1.5, color);
            }
        }
        Icon::Stop => {
            let side = s * 0.46;
            let square = Rect::from_center_size(c, Vec2::splat(side));
            painter.rect_filled(square, 2.0, color);
        }
        Icon::Open => {
            let body = Rect::from_center_size(
                c + Vec2::new(0.0, s * 0.06),
                Vec2::new(s * 0.62, s * 0.40),
            );
            painter.rect_filled(body, 2.0, color);
            let tab = Rect::from_min_size(
                Pos2::new(body.left(), body.top() - s * 0.14),
                Vec2::new(s * 0.28, s * 0.16),
            );
            painter.rect_filled(tab, 2.0, color);
        }
        Icon::Previous => {
            let bar = Rect::from_center_size(
                Pos2::new(c.x - s * 0.26, c.y),
                Vec2::new(s * 0.10, s * 0.52),
            );
            painter.rect_filled(bar, 1.0, color);
            painter.add(Shape::convex_polygon(
                vec![
                    Pos2::new(c.x + s * 0.26, c.y - s * 0.28),
                    Pos2::new(c.x - s * 0.12, c.y),
                    Pos2::new(c.x + s * 0.26, c.y + s * 0.28),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Next => {
            let bar = Rect::from_center_size(
                Pos2::new(c.x + s * 0.26, c.y),
                Vec2::new(s * 0.10, s * 0.52),
            );
            painter.rect_filled(bar, 1.0, color);
            painter.add(Shape::convex_polygon(
                vec![
                    Pos2::new(c.x - s * 0.26, c.y - s * 0.28),
                    Pos2::new(c.x + s * 0.12, c.y),
                    Pos2::new(c.x - s * 0.26, c.y + s * 0.28),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Volume | Icon::Muted => {
            let body = Rect::from_center_size(
                Pos2::new(c.x - s * 0.16, c.y),
                Vec2::new(s * 0.18, s * 0.28),
            );
            painter.rect_filled(body, 1.0, color);
            painter.add(Shape::convex_polygon(
                vec![
                    Pos2::new(body.right() - 1.0, body.top()),
                    Pos2::new(c.x + s * 0.08, c.y - s * 0.30),
                    Pos2::new(c.x + s * 0.08, c.y + s * 0.30),
                    Pos2::new(body.right() - 1.0, body.bottom()),
                ],
                color,
                Stroke::NONE,
            ));
            if matches!(icon, Icon::Volume) {
                let origin = Pos2::new(c.x + s * 0.02, c.y);
                for radius in [s * 0.18, s * 0.30] {
                    let mut points = Vec::new();
                    for step in 0..=10 {
                        let angle = -0.85 + (1.70 * step as f32 / 10.0);
                        points.push(Pos2::new(
                            origin.x + radius * angle.cos(),
                            origin.y + radius * angle.sin(),
                        ));
                    }
                    painter.add(Shape::line(points, Stroke::new(1.8_f32, color)));
                }
            } else {
                let stroke = Stroke::new(2.0_f32, color);
                painter.line_segment(
                    [
                        Pos2::new(c.x + s * 0.16, c.y - s * 0.16),
                        Pos2::new(c.x + s * 0.40, c.y + s * 0.16),
                    ],
                    stroke,
                );
                painter.line_segment(
                    [
                        Pos2::new(c.x + s * 0.40, c.y - s * 0.16),
                        Pos2::new(c.x + s * 0.16, c.y + s * 0.16),
                    ],
                    stroke,
                );
            }
        }
        Icon::Layers => {
            let stroke = Stroke::new(1.6_f32, color);
            let top = vec![
                Pos2::new(c.x, c.y - s * 0.30),
                Pos2::new(c.x + s * 0.34, c.y - s * 0.10),
                Pos2::new(c.x, c.y + s * 0.08),
                Pos2::new(c.x - s * 0.34, c.y - s * 0.10),
            ];
            painter.add(Shape::closed_line(top, stroke));
            let mid = vec![
                Pos2::new(c.x - s * 0.34, c.y + s * 0.06),
                Pos2::new(c.x, c.y + s * 0.24),
                Pos2::new(c.x + s * 0.34, c.y + s * 0.06),
            ];
            painter.add(Shape::line(mid, stroke));
        }
        Icon::Monitor => {
            let screen = Rect::from_center_size(
                c - Vec2::new(0.0, s * 0.06),
                Vec2::new(s * 0.68, s * 0.46),
            );
            painter.rect_stroke(
                screen,
                2.0,
                Stroke::new(1.7_f32, color),
                egui::StrokeKind::Inside,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x, screen.bottom()),
                    Pos2::new(c.x, screen.bottom() + s * 0.14),
                ],
                Stroke::new(1.8_f32, color),
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.18, screen.bottom() + s * 0.14),
                    Pos2::new(c.x + s * 0.18, screen.bottom() + s * 0.14),
                ],
                Stroke::new(1.8_f32, color),
            );
        }
        Icon::Standby => {
            let screen = Rect::from_center_size(c, Vec2::new(s * 0.62, s * 0.44));
            painter.rect_stroke(
                screen,
                2.0,
                Stroke::new(1.6_f32, color),
                egui::StrokeKind::Inside,
            );
            painter.line_segment(
                [
                    Pos2::new(screen.left() + 2.0, screen.bottom() - 2.0),
                    Pos2::new(screen.right() - 2.0, screen.top() + 2.0),
                ],
                Stroke::new(1.8_f32, color),
            );
        }
        Icon::Loop => {
            let r = Rect::from_center_size(c, Vec2::new(s * 0.56, s * 0.36));
            painter.rect_stroke(
                r,
                5.0,
                Stroke::new(1.7_f32, color),
                egui::StrokeKind::Inside,
            );
            painter.add(Shape::convex_polygon(
                vec![
                    Pos2::new(r.right() - 2.0, r.top() - 4.0),
                    Pos2::new(r.right() + 4.0, r.top()),
                    Pos2::new(r.right() - 2.0, r.top() + 4.0),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Icon::OnAir => {
            painter.circle_filled(c, s * 0.14, color);
            for radius in [s * 0.28, s * 0.40] {
                for sign in [-1.0_f32, 1.0_f32] {
                    let mut pts = Vec::new();
                    for step in 0..=8 {
                        let a = -0.7 + 1.4 * step as f32 / 8.0;
                        pts.push(Pos2::new(
                            c.x + sign * radius * a.cos(),
                            c.y + radius * a.sin(),
                        ));
                    }
                    painter.add(Shape::line(pts, Stroke::new(1.5_f32, color)));
                }
            }
        }
        Icon::Fullscreen => {
            let stroke = Stroke::new(1.8_f32, color);
            let d = s * 0.30;
            let arm = s * 0.16;
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let corner = Pos2::new(c.x + sx * d, c.y + sy * d);
                painter.line_segment([corner, Pos2::new(corner.x - sx * arm, corner.y)], stroke);
                painter.line_segment([corner, Pos2::new(corner.x, corner.y - sy * arm)], stroke);
            }
        }
    }
}
