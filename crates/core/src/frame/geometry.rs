use crate::frame_math::frame_world;
use crate::{CANVAS_GRID_STEP, Handle, MIN_WIDTH, resize_uniform, snap_frame_resize, snap_move};

use super::{Frame, FrameRect};

#[must_use]
pub fn canvas_at(canvas_count: usize, x: f32, y: f32) -> Option<usize> {
    if canvas_count == 0 || !(0.0..=1.0).contains(&y) || x < 0.0 || x > canvas_count as f32 {
        return None;
    }
    if (x - canvas_count as f32).abs() <= f32::EPSILON {
        Some(canvas_count - 1)
    } else {
        Some(x.floor() as usize)
    }
}

#[must_use]
pub fn canvases_touched(canvas_count: usize, x0: f32, y0: f32, x1: f32, y1: f32) -> Vec<usize> {
    if !intervals_touch(y0, y1, 0.0, 1.0) {
        return Vec::new();
    }
    (0..canvas_count)
        .filter(|index| {
            let start = *index as f32;
            intervals_touch(x0, x1, start, start + 1.0)
        })
        .collect()
}

fn intervals_touch(a0: f32, a1: f32, b0: f32, b1: f32) -> bool {
    let (a0, a1) = if a0 <= a1 { (a0, a1) } else { (a1, a0) };
    let (b0, b1) = if b0 <= b1 { (b0, b1) } else { (b1, b0) };
    a1 + 1.0e-5 >= b0 && b1 + 1.0e-5 >= a0
}

pub(super) fn frame_on_canvas(frame: &Frame, index: usize, ratio: f32) -> bool {
    if frame.rotation.abs() <= 1.0e-5 {
        let x0 = index as f32;
        let x1 = x0 + 1.0;
        let ix0 = frame.x.max(x0);
        let iy0 = frame.y.max(0.0);
        let ix1 = (frame.x + frame.w).min(x1);
        let iy1 = (frame.y + frame.h).min(1.0);
        return ix1 - ix0 > 1.0e-5 && iy1 - iy0 > 1.0e-5;
    }
    let ratio = ratio.max(1.0e-4);
    let quad = frame_corners_iso(frame, ratio);
    let x0 = index as f32 * ratio;
    let x1 = (index as f32 + 1.0) * ratio;
    let canvas = [[x0, 0.0], [x1, 0.0], [x1, 1.0], [x0, 1.0]];
    polygons_overlap(&quad, &canvas)
}

fn frame_corners_iso(frame: &Frame, ratio: f32) -> [[f32; 2]; 4] {
    let corners = [
        (frame.x, frame.y),
        (frame.x + frame.w, frame.y),
        (frame.x + frame.w, frame.y + frame.h),
        (frame.x, frame.y + frame.h),
    ];
    let mut iso = [[0.0; 2]; 4];
    for (index, (x, y)) in corners.into_iter().enumerate() {
        let (world_x, world_y) = frame_world(frame, ratio, x, y);
        iso[index] = [world_x * ratio, world_y];
    }
    iso
}

fn polygons_overlap(a: &[[f32; 2]], b: &[[f32; 2]]) -> bool {
    for poly in [a, b] {
        for index in 0..poly.len() {
            let start = poly[index];
            let end = poly[(index + 1) % poly.len()];
            let axis = [end[1] - start[1], start[0] - end[0]];
            if separated(a, b, axis) {
                return false;
            }
        }
    }
    true
}

fn separated(a: &[[f32; 2]], b: &[[f32; 2]], axis: [f32; 2]) -> bool {
    let len = (axis[0] * axis[0] + axis[1] * axis[1]).sqrt();
    if len < 1.0e-8 {
        return false;
    }
    let axis = [axis[0] / len, axis[1] / len];
    let (a0, a1) = project(a, axis);
    let (b0, b1) = project(b, axis);
    a1.min(b1) - a0.max(b0) <= 1.0e-5
}

fn project(poly: &[[f32; 2]], axis: [f32; 2]) -> (f32, f32) {
    let mut min = f32::INFINITY;
    let mut max = f32::NEG_INFINITY;
    for point in poly {
        let dot = point[0] * axis[0] + point[1] * axis[1];
        min = min.min(dot);
        max = max.max(dot);
    }
    (min, max)
}

#[must_use]
pub fn photo_on_canvases(frame: &Frame, canvas_count: usize) -> Option<FrameRect> {
    let right = canvas_count.max(1) as f32;
    let x0 = frame.x.max(0.0);
    let y0 = frame.y.max(0.0);
    let x1 = (frame.x + frame.w).min(right);
    let y1 = (frame.y + frame.h).min(1.0);
    let w = x1 - x0;
    let h = y1 - y0;
    if w <= 1.0e-5 || h <= 1.0e-5 {
        None
    } else {
        Some(FrameRect { x: x0, y: y0, w, h })
    }
}

#[must_use]
pub fn snap_frame(frame: &Frame, step: f32) -> (f32, f32) {
    snap_move(frame.x, frame.y, frame.w, frame.h, step)
}

#[must_use]
pub fn snap_frame_to_grid(frame: &Frame) -> (f32, f32) {
    snap_frame(frame, CANVAS_GRID_STEP)
}

#[must_use]
pub fn snap_resized_frame_to_grid(
    handle: Handle,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) -> (f32, f32, f32, f32) {
    snap_frame_resize(handle, x, y, w, h, CANVAS_GRID_STEP)
}

#[must_use]
pub fn resize_frame(
    rect: FrameRect,
    handle: Handle,
    pointer_x: f32,
    pointer_y: f32,
    lock_aspect: bool,
) -> FrameRect {
    let FrameRect { x, y, w, h } = rect;
    if lock_aspect {
        let (nx, ny, nw) = resize_uniform(x, y, w, h, handle, pointer_x, pointer_y);
        let aspect = if w.abs() < 1.0e-4 { 1.0 } else { h / w };
        let nh = (nw * aspect).max(MIN_WIDTH);
        return FrameRect {
            x: nx,
            y: ny,
            w: nw.max(MIN_WIDTH),
            h: nh,
        };
    }
    let (x, y, w, h) = resize_frame_free(x, y, w, h, handle, pointer_x, pointer_y);
    FrameRect { x, y, w, h }
}

fn resize_frame_free(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    handle: Handle,
    pointer_x: f32,
    pointer_y: f32,
) -> (f32, f32, f32, f32) {
    let left0 = x;
    let right0 = x + w;
    let top0 = y;
    let bottom0 = y + h;
    let (left, right) = match handle {
        Handle::N | Handle::S => (left0, right0),
        Handle::E | Handle::Ne | Handle::Se => (left0, pointer_x.max(left0 + MIN_WIDTH)),
        Handle::W | Handle::Nw | Handle::Sw => (pointer_x.min(right0 - MIN_WIDTH), right0),
    };
    let (top, bottom) = match handle {
        Handle::E | Handle::W => (top0, bottom0),
        Handle::S | Handle::Se | Handle::Sw => (top0, pointer_y.max(top0 + MIN_WIDTH)),
        Handle::N | Handle::Ne | Handle::Nw => (pointer_y.min(bottom0 - MIN_WIDTH), bottom0),
    };
    (
        left,
        top,
        (right - left).max(MIN_WIDTH),
        (bottom - top).max(MIN_WIDTH),
    )
}
