use eframe::egui;
use pudduscroll_core::{Frame, Handle, frame_world, photo_on_canvases};

use crate::ui::{CROP_HANDLE_HIT, DEFAULT_EDITOR_ZOOM, EDITOR_ZOOM_SPEED, MAX_EDITOR_ZOOM};

pub(in crate::ui) fn photo_screen(strip: egui::Rect, count: usize, frame: &Frame) -> egui::Rect {
    let Some(bounds) = photo_on_canvases(frame, count) else {
        return egui::Rect::NOTHING;
    };
    norm_rect(strip, count, bounds.x, bounds.y, bounds.w, bounds.h)
}

pub(in crate::ui) fn rotate_handle_geometry(
    screen: egui::Rect,
    angle: f32,
) -> (egui::Pos2, egui::Pos2) {
    let center = screen.center();
    let (sin, cos) = angle.sin_cos();
    let dir = egui::vec2(sin, -cos);
    let half_w = screen.width() * 0.5;
    let half_h = screen.height() * 0.5;
    let along_x = if dir.x.abs() < 1.0e-4 {
        f32::INFINITY
    } else {
        half_w / dir.x.abs()
    };
    let along_y = if dir.y.abs() < 1.0e-4 {
        f32::INFINITY
    } else {
        half_h / dir.y.abs()
    };
    let edge = center + dir * along_x.min(along_y);
    (edge, edge + dir * 28.0)
}

pub(in crate::ui) fn rotate_handle_hit(screen: egui::Rect, angle: f32, pos: egui::Pos2) -> bool {
    let (_, handle) = rotate_handle_geometry(screen, angle);
    handle.distance(pos) <= 16.0
}

pub(in crate::ui) fn rotate_around(
    center: egui::Pos2,
    point: egui::Pos2,
    angle: f32,
) -> egui::Pos2 {
    let delta = point - center;
    let (sin, cos) = angle.sin_cos();
    center + egui::vec2(delta.x * cos - delta.y * sin, delta.x * sin + delta.y * cos)
}

pub(in crate::ui) fn spun_points(rect: egui::Rect, angle: f32) -> [(Handle, egui::Pos2); 8] {
    let center = rect.center();
    handle_points(rect).map(|(handle, point)| (handle, rotate_around(center, point, angle)))
}

pub(in crate::ui) fn spun_handle_at(
    rect: egui::Rect,
    angle: f32,
    pos: egui::Pos2,
) -> Option<Handle> {
    spun_points(rect, angle)
        .into_iter()
        .find(|(_, point)| handle_target(*point).contains(pos))
        .map(|(handle, _)| handle)
}

pub(in crate::ui) fn frame_screen_corners(
    strip: egui::Rect,
    count: usize,
    frame: &Frame,
    ratio: f32,
) -> [egui::Pos2; 4] {
    let corners = [
        (frame.x, frame.y),
        (frame.x + frame.w, frame.y),
        (frame.x + frame.w, frame.y + frame.h),
        (frame.x, frame.y + frame.h),
    ];
    corners.map(|(x, y)| {
        let (world_x, world_y) = frame_world(frame, ratio, x, y);
        norm_pos(strip, count, world_x, world_y)
    })
}

fn norm_pos(strip: egui::Rect, count: usize, x: f32, y: f32) -> egui::Pos2 {
    let canvas_w = strip.width() / count.max(1) as f32;
    egui::pos2(strip.min.x + x * canvas_w, strip.min.y + y * strip.height())
}

pub(in crate::ui) fn next_editor_zoom(current: f32, scroll_y: f32) -> f32 {
    let next = (current * (scroll_y * EDITOR_ZOOM_SPEED).exp()).min(MAX_EDITOR_ZOOM);
    if next.is_finite() && next > 0.0 {
        next
    } else {
        current
    }
}

pub(in crate::ui) fn zoom_strip_pan(
    strip_pan: egui::Vec2,
    size: egui::Vec2,
    new_size: egui::Vec2,
    pointer_in_bounds: egui::Vec2,
) -> egui::Vec2 {
    let fx = (pointer_in_bounds.x - strip_pan.x) / size.x.max(1.0);
    let fy = (pointer_in_bounds.y - strip_pan.y) / size.y.max(1.0);
    pointer_in_bounds - egui::vec2(fx * new_size.x, fy * new_size.y)
}

pub(in crate::ui) fn editor_strip_size(
    bounds: egui::Rect,
    zoom: f32,
    ratio: f32,
    count: usize,
) -> egui::Vec2 {
    let fit_h = (bounds.height() - 36.0).max(120.0);
    let canvas_h = fit_h * zoom;
    let canvas_w = canvas_h * ratio;
    egui::vec2(canvas_w * count.max(1) as f32, canvas_h)
}

pub(in crate::ui) fn fit_editor_zoom(bounds: egui::Rect, ratio: f32, count: usize) -> f32 {
    let pad = 36.0;
    let fit_h = (bounds.height() - pad).max(120.0);
    let avail_w = (bounds.width() - pad).max(1.0);
    let strip_w_at_1 = fit_h * ratio * count.max(1) as f32;
    let zoom_w = avail_w / strip_w_at_1.max(1.0);
    zoom_w.min(DEFAULT_EDITOR_ZOOM)
}

pub(in crate::ui) fn screen_to_norm(
    strip: egui::Rect,
    count: usize,
    pos: egui::Pos2,
) -> (f32, f32) {
    let canvas_w = strip.width() / count.max(1) as f32;
    let x = (pos.x - strip.min.x) / canvas_w.max(1.0);
    let y = (pos.y - strip.min.y) / strip.height().max(1.0);
    (x, y)
}

pub(in crate::ui) fn norm_rect(
    strip: egui::Rect,
    count: usize,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) -> egui::Rect {
    let canvas_w = strip.width() / count.max(1) as f32;
    egui::Rect::from_min_max(
        egui::pos2(strip.min.x + x * canvas_w, strip.min.y + y * strip.height()),
        egui::pos2(
            strip.min.x + (x + w) * canvas_w,
            strip.min.y + (y + h) * strip.height(),
        ),
    )
}

pub(in crate::ui) fn frame_screen(strip: egui::Rect, count: usize, frame: &Frame) -> egui::Rect {
    norm_rect(strip, count, frame.x, frame.y, frame.w, frame.h)
}

pub(in crate::ui) fn handle_points(rect: egui::Rect) -> [(Handle, egui::Pos2); 8] {
    let center = rect.center();
    [
        (Handle::Nw, rect.left_top()),
        (Handle::Ne, rect.right_top()),
        (Handle::Sw, rect.left_bottom()),
        (Handle::Se, rect.right_bottom()),
        (Handle::N, egui::pos2(center.x, rect.top())),
        (Handle::S, egui::pos2(center.x, rect.bottom())),
        (Handle::W, egui::pos2(rect.left(), center.y)),
        (Handle::E, egui::pos2(rect.right(), center.y)),
    ]
}

fn handle_target(point: egui::Pos2) -> egui::Rect {
    egui::Rect::from_center_size(point, egui::vec2(20.0, 20.0))
}

fn crop_handle_target(point: egui::Pos2) -> egui::Rect {
    egui::Rect::from_center_size(
        point,
        egui::vec2(CROP_HANDLE_HIT * 2.0, CROP_HANDLE_HIT * 2.0),
    )
}

pub(in crate::ui) fn crop_handle_at(rect: egui::Rect, pos: egui::Pos2) -> Option<Handle> {
    handle_points(rect)
        .into_iter()
        .find(|(_, point)| crop_handle_target(*point).contains(pos))
        .map(|(handle, _)| handle)
}

pub(in crate::ui) fn cursor_for(handle: Handle) -> egui::CursorIcon {
    match handle {
        Handle::N | Handle::S => egui::CursorIcon::ResizeVertical,
        Handle::E | Handle::W => egui::CursorIcon::ResizeHorizontal,
        Handle::Ne | Handle::Sw => egui::CursorIcon::ResizeNeSw,
        Handle::Nw | Handle::Se => egui::CursorIcon::ResizeNwSe,
    }
}
