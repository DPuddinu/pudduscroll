use eframe::egui;
use pudduscroll_core::{Frame, border_thickness};

use super::geometry::rotate_handle_geometry;
use crate::ui::ACCENT;

const FRAME_OUTLINE: f32 = 2.0;
const CANVAS_EDGE_SLACK: f32 = 0.75;

pub(in crate::ui) fn paint_frame(
    painter: &egui::Painter,
    rect: egui::Rect,
    clip: egui::Rect,
    width: f32,
    color: egui::Color32,
) {
    let rect = rect.intersect(clip.shrink(1.0));
    if width <= 0.0 || rect.width() <= width * 2.0 || rect.height() <= width * 2.0 {
        return;
    }
    let bands = [
        egui::Rect::from_min_max(
            rect.left_top(),
            egui::pos2(rect.right(), rect.top() + width),
        ),
        egui::Rect::from_min_max(
            egui::pos2(rect.left(), rect.bottom() - width),
            rect.right_bottom(),
        ),
        egui::Rect::from_min_max(
            egui::pos2(rect.left(), rect.top() + width),
            egui::pos2(rect.left() + width, rect.bottom() - width),
        ),
        egui::Rect::from_min_max(
            egui::pos2(rect.right() - width, rect.top() + width),
            egui::pos2(rect.right(), rect.bottom() - width),
        ),
    ];
    for band in bands {
        if band.is_positive() {
            painter.rect_filled(band, 0.0, color);
        }
    }
}

#[must_use]
pub(super) fn frame_outline_bands(
    screen: egui::Rect,
    strip: egui::Rect,
    count: usize,
    mark_edge: bool,
) -> [egui::Rect; 4] {
    if screen.width() <= FRAME_OUTLINE * 2.0 || screen.height() <= FRAME_OUTLINE * 2.0 {
        return [egui::Rect::NOTHING; 4];
    }
    let (left_min, left_max) = edge_span(
        on_column(strip, count, screen.left()),
        screen.left(),
        mark_edge,
        1.0,
    );
    let (right_min, right_max) = edge_span(
        on_column(strip, count, screen.right()),
        screen.right(),
        mark_edge,
        -1.0,
    );
    let (top_min, top_max) = edge_span(on_row(strip, screen.top()), screen.top(), mark_edge, 1.0);
    let (bottom_min, bottom_max) = edge_span(
        on_row(strip, screen.bottom()),
        screen.bottom(),
        mark_edge,
        -1.0,
    );
    [
        egui::Rect::from_min_max(
            egui::pos2(left_min, top_min),
            egui::pos2(right_max, top_max),
        ),
        egui::Rect::from_min_max(
            egui::pos2(left_min, bottom_min),
            egui::pos2(right_max, bottom_max),
        ),
        egui::Rect::from_min_max(
            egui::pos2(left_min, top_max),
            egui::pos2(left_max, bottom_min),
        ),
        egui::Rect::from_min_max(
            egui::pos2(right_min, top_max),
            egui::pos2(right_max, bottom_min),
        ),
    ]
}

pub(in crate::ui) fn paint_frame_outline(
    painter: &egui::Painter,
    screen: egui::Rect,
    strip: egui::Rect,
    count: usize,
    clip: egui::Rect,
    color: egui::Color32,
    mark_edge: bool,
) {
    for band in frame_outline_bands(screen, strip, count, mark_edge) {
        let band = band.intersect(clip);
        if band.is_positive() {
            painter.rect_filled(band, 0.0, color);
        }
    }
}

fn edge_span(on_grid: bool, at: f32, mark_edge: bool, into_frame: f32) -> (f32, f32) {
    let (thick, sign) = if on_grid {
        if !mark_edge {
            return (at, at);
        }
        (FRAME_OUTLINE * 0.5, -into_frame)
    } else {
        (FRAME_OUTLINE, into_frame)
    };
    let delta = thick * sign;
    if delta >= 0.0 {
        (at, at + delta)
    } else {
        (at + delta, at)
    }
}

fn on_column(strip: egui::Rect, count: usize, x: f32) -> bool {
    let canvas_w = strip.width() / count.max(1) as f32;
    if canvas_w <= f32::EPSILON {
        return false;
    }
    let n = (x - strip.min.x) / canvas_w;
    let nearest = n.round();
    (0.0..=count.max(1) as f32).contains(&nearest)
        && (n - nearest).abs() * canvas_w <= CANVAS_EDGE_SLACK
}

fn on_row(strip: egui::Rect, y: f32) -> bool {
    (y - strip.top()).abs() <= CANVAS_EDGE_SLACK || (y - strip.bottom()).abs() <= CANVAS_EDGE_SLACK
}

pub(in crate::ui) fn paint_resize_handle(
    painter: &egui::Painter,
    center: egui::Pos2,
    size: f32,
    clip: egui::Rect,
) {
    let handle =
        egui::Rect::from_center_size(center, egui::vec2(size, size)).intersect(clip.shrink(1.0));
    if handle.width() < 2.0 || handle.height() < 2.0 {
        return;
    }
    painter.rect_filled(handle, 2.0, egui::Color32::WHITE);
    paint_frame(painter, handle, handle, 1.5, ACCENT);
}

pub(in crate::ui) fn paint_photo_border(
    painter: &egui::Painter,
    screen: egui::Rect,
    clip: egui::Rect,
    frame: &Frame,
    canvas_size: egui::Vec2,
) {
    let thickness = border_thickness(frame.border, canvas_size.x, canvas_size.y);
    if thickness <= 0.5 {
        return;
    }
    let color = frame.border_color;
    let painter = painter.with_clip_rect(clip);
    painter.rect_stroke(
        screen,
        0.0,
        egui::Stroke::new(
            thickness,
            egui::Color32::from_rgba_unmultiplied(color[0], color[1], color[2], color[3]),
        ),
        egui::StrokeKind::Inside,
    );
}

pub(in crate::ui) fn paint_spun_outline(
    painter: &egui::Painter,
    corners: &[egui::Pos2; 4],
    color: egui::Color32,
) {
    let stroke = egui::Stroke::new(FRAME_OUTLINE, color);
    for index in 0..4 {
        painter.line_segment([corners[index], corners[(index + 1) % 4]], stroke);
    }
}

pub(in crate::ui) fn paint_spun_border(
    painter: &egui::Painter,
    corners: &[egui::Pos2; 4],
    thickness: f32,
    color: egui::Color32,
) {
    if thickness <= 0.5 {
        return;
    }
    let stroke = egui::Stroke::new(thickness, color);
    for index in 0..4 {
        painter.line_segment([corners[index], corners[(index + 1) % 4]], stroke);
    }
}

pub(in crate::ui) fn paint_rotate_handle(painter: &egui::Painter, screen: egui::Rect, angle: f32) {
    let (edge, handle) = rotate_handle_geometry(screen, angle);
    painter.line_segment([edge, handle], egui::Stroke::new(2.0, ACCENT));
    painter.circle_filled(handle, 7.0, egui::Color32::WHITE);
    painter.circle_stroke(handle, 7.0, egui::Stroke::new(2.0, ACCENT));
}
