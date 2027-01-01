use super::{Handle, MIN_WIDTH, anchor_start};

#[must_use]
pub fn resize_uniform(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    handle: Handle,
    pointer_x: f32,
    pointer_y: f32,
) -> (f32, f32, f32) {
    let aspect = if w.abs() < 1e-4 { 1.0 } else { h / w };
    let aspect = if aspect.abs() < 1e-6 { 1.0 } else { aspect };
    match handle {
        Handle::E => {
            let new_w = (pointer_x - x).max(MIN_WIDTH);
            let new_h = new_w * aspect;
            let cy = y + h * 0.5;
            (x, cy - new_h * 0.5, new_w)
        }
        Handle::W => {
            let right = x + w;
            let new_w = (right - pointer_x).max(MIN_WIDTH);
            let new_h = new_w * aspect;
            let cy = y + h * 0.5;
            (right - new_w, cy - new_h * 0.5, new_w)
        }
        Handle::S => {
            let new_h = (pointer_y - y).max(MIN_WIDTH * aspect);
            let new_w = new_h / aspect;
            let cx = x + w * 0.5;
            (cx - new_w * 0.5, y, new_w)
        }
        Handle::N => {
            let bottom = y + h;
            let new_h = (bottom - pointer_y).max(MIN_WIDTH * aspect);
            let new_w = new_h / aspect;
            let cx = x + w * 0.5;
            (cx - new_w * 0.5, bottom - new_h, new_w)
        }
        Handle::Se | Handle::Sw | Handle::Ne | Handle::Nw => {
            let anchor_left = matches!(handle, Handle::Se | Handle::Ne);
            let anchor_top = matches!(handle, Handle::Sw | Handle::Se);
            let ax = if anchor_left { x } else { x + w };
            let ay = if anchor_top { y } else { y + h };
            let sign_x = if anchor_left { 1.0 } else { -1.0 };
            let sign_y = if anchor_top { 1.0 } else { -1.0 };
            let from_x = (pointer_x - ax) * sign_x;
            let from_y = (pointer_y - ay) * sign_y / aspect;
            let new_w = f32::midpoint(from_x, from_y).max(MIN_WIDTH);
            let new_h = new_w * aspect;
            let nx = if anchor_left { ax } else { ax - new_w };
            let ny = if anchor_top { ay } else { ay - new_h };
            (nx, ny, new_w)
        }
    }
}

fn snap_scalar(value: f32, step: f32) -> f32 {
    if step <= 1e-8 {
        return value;
    }
    (value / step).round() * step
}

fn snap_edge_pair(origin: f32, size: f32, step: f32) -> f32 {
    let start_delta = snap_scalar(origin, step) - origin;
    let end = origin + size;
    let end_delta = snap_scalar(end, step) - end;
    if start_delta.abs() <= end_delta.abs() {
        origin + start_delta
    } else {
        origin + end_delta
    }
}

#[must_use]
pub fn snap_move(x: f32, y: f32, w: f32, h: f32, step: f32) -> (f32, f32) {
    (snap_edge_pair(x, w, step), snap_edge_pair(y, h, step))
}

#[must_use]
pub fn snap_resize(handle: Handle, x: f32, y: f32, w: f32, h: f32, step: f32) -> (f32, f32, f32) {
    let aspect = if w.abs() < 1e-4 { 1.0 } else { h / w };
    let aspect = if aspect.abs() < 1e-6 { 1.0 } else { aspect };
    match handle {
        Handle::E => {
            let left = x;
            let cy = y + h * 0.5;
            let right = snap_scalar(x + w, step);
            let new_w = (right - left).max(MIN_WIDTH);
            let new_h = new_w * aspect;
            (left, cy - new_h * 0.5, new_w)
        }
        Handle::W => {
            let right = x + w;
            let cy = y + h * 0.5;
            let left = snap_scalar(x, step);
            let new_w = (right - left).max(MIN_WIDTH);
            let new_h = new_w * aspect;
            (right - new_w, cy - new_h * 0.5, new_w)
        }
        Handle::S => {
            let top = y;
            let cx = x + w * 0.5;
            let bottom = snap_scalar(y + h, step);
            let new_h = (bottom - top).max(MIN_WIDTH * aspect);
            let new_w = new_h / aspect;
            (cx - new_w * 0.5, top, new_w)
        }
        Handle::N => {
            let bottom = y + h;
            let cx = x + w * 0.5;
            let top = snap_scalar(y, step);
            let new_h = (bottom - top).max(MIN_WIDTH * aspect);
            let new_w = new_h / aspect;
            (cx - new_w * 0.5, bottom - new_h, new_w)
        }
        Handle::Se | Handle::Sw | Handle::Ne | Handle::Nw => {
            snap_resize_corner(handle, x, y, w, h, aspect, step)
        }
    }
}

fn snap_open_edge(moving: f32, fixed: f32, step: f32) -> f32 {
    let snapped = snap_scalar(moving, step);
    if (snapped - fixed).abs() >= MIN_WIDTH {
        snapped
    } else {
        moving
    }
}

#[must_use]
pub fn snap_frame_resize(
    handle: Handle,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    step: f32,
) -> (f32, f32, f32, f32) {
    let left = x;
    let right = x + w;
    let top = y;
    let bottom = y + h;
    let (left, right) = match handle {
        Handle::N | Handle::S => (left, right),
        Handle::E | Handle::Ne | Handle::Se => (left, snap_open_edge(right, left, step)),
        Handle::W | Handle::Nw | Handle::Sw => (snap_open_edge(left, right, step), right),
    };
    let (top, bottom) = match handle {
        Handle::E | Handle::W => (top, bottom),
        Handle::S | Handle::Se | Handle::Sw => (top, snap_open_edge(bottom, top, step)),
        Handle::N | Handle::Ne | Handle::Nw => (snap_open_edge(top, bottom, step), bottom),
    };
    (left, top, right - left, bottom - top)
}

#[must_use]
pub fn snap_edited_frame_resize(
    handle: Handle,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    step: f32,
) -> (f32, f32, f32, f32) {
    let lock = matches!(handle, Handle::Ne | Handle::Nw | Handle::Se | Handle::Sw);
    if lock {
        let aspect = if w.abs() < 1e-4 { 1.0 } else { h / w };
        let aspect = if aspect.abs() < 1e-6 { 1.0 } else { aspect };
        let (x, y, w) = snap_resize(handle, x, y, w, h, step);
        (x, y, w, w * aspect)
    } else {
        snap_frame_resize(handle, x, y, w, h, step)
    }
}

fn snapped_axis_span(
    start: f32,
    len: f32,
    anchor_start_edge: bool,
    step: f32,
    min: f32,
) -> (f32, f32) {
    let anchor = if anchor_start_edge {
        start
    } else {
        start + len
    };
    let moving = if anchor_start_edge {
        start + len
    } else {
        start
    };
    let snapped = snap_scalar(moving, step);
    let span = if anchor_start_edge {
        (snapped - anchor).max(min)
    } else {
        (anchor - snapped).max(min)
    };
    (anchor, span)
}

fn snap_resize_corner(
    handle: Handle,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    aspect: f32,
    step: f32,
) -> (f32, f32, f32) {
    let anchor_left = matches!(handle, Handle::Se | Handle::Ne);
    let anchor_top = matches!(handle, Handle::Sw | Handle::Se);
    let (ax, width_from_x) = snapped_axis_span(x, w, anchor_left, step, MIN_WIDTH);
    let height_from_x = width_from_x * aspect;
    let delta_x = (width_from_x - w, height_from_x - h);
    let (ay, height_from_y) = snapped_axis_span(y, h, anchor_top, step, MIN_WIDTH * aspect);
    let width_from_y = height_from_y / aspect;
    let delta_y = (width_from_y - w, height_from_y - h);
    let x_dist = delta_x.0 * delta_x.0 + delta_x.1 * delta_x.1;
    let y_dist = delta_y.0 * delta_y.0 + delta_y.1 * delta_y.1;
    let (final_w, final_h) = if x_dist <= y_dist {
        (width_from_x, height_from_x)
    } else {
        (width_from_y, height_from_y)
    };
    (
        anchor_start(ax, final_w, anchor_left),
        anchor_start(ay, final_h, anchor_top),
        final_w,
    )
}
