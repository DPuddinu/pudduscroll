use super::crop::MIN_CROP;
use super::{Crop, Handle, anchor_start};

#[must_use]
pub fn resize_crop_inside(
    origin: Crop,
    handle: Handle,
    pointer_x: f32,
    pointer_y: f32,
    lock_ratio: Option<f32>,
) -> Crop {
    let origin = origin.clamp();
    match lock_ratio {
        Some(ratio) => resize_locked(origin, handle, pointer_x, pointer_y, ratio.max(1.0e-4)),
        None => resize_free(origin, handle, pointer_x, pointer_y),
    }
}

fn resize_free(origin: Crop, handle: Handle, pointer_x: f32, pointer_y: f32) -> Crop {
    let left0 = origin.x;
    let right0 = origin.x + origin.w;
    let top0 = origin.y;
    let bottom0 = origin.y + origin.h;
    let (x, w) = if matches!(handle, Handle::N | Handle::S) {
        (left0, origin.w)
    } else if matches!(handle, Handle::E | Handle::Ne | Handle::Se) {
        let right = pointer_x.clamp(left0 + MIN_CROP, 1.0);
        (left0, right - left0)
    } else {
        let left = pointer_x.clamp(0.0, right0 - MIN_CROP);
        (left, right0 - left)
    };
    let (y, h) = if matches!(handle, Handle::E | Handle::W) {
        (top0, origin.h)
    } else if matches!(handle, Handle::S | Handle::Se | Handle::Sw) {
        let bottom = pointer_y.clamp(top0 + MIN_CROP, 1.0);
        (top0, bottom - top0)
    } else {
        let top = pointer_y.clamp(0.0, bottom0 - MIN_CROP);
        (top, bottom0 - top)
    };
    Crop { x, y, w, h }
}

fn resize_locked(origin: Crop, handle: Handle, pointer_x: f32, pointer_y: f32, ratio: f32) -> Crop {
    match handle {
        Handle::E | Handle::W | Handle::N | Handle::S => {
            resize_locked_edge(origin, handle, pointer_x, pointer_y, ratio)
        }
        Handle::Ne | Handle::Nw | Handle::Se | Handle::Sw => {
            resize_locked_corner(origin, handle, pointer_x, pointer_y, ratio)
        }
    }
}

fn axis_room(center: f32) -> f32 {
    (center * 2.0).min((1.0 - center) * 2.0).max(0.0)
}

fn locked_min_w(ratio: f32, max_w: f32, max_h: f32) -> f32 {
    let want = MIN_CROP.max(MIN_CROP * ratio);
    let fit = max_w.min(max_h * ratio).max(0.0);
    want.min(fit)
}

fn clamp_locked_size(w: f32, ratio: f32, max_w: f32, max_h: f32) -> (f32, f32) {
    let max_w = max_w.clamp(0.0, 1.0);
    let max_h = max_h.clamp(0.0, 1.0);
    let mut width = w.max(0.0).min(max_w);
    let mut height = width / ratio;
    if height > max_h {
        height = max_h;
        width = height * ratio;
    }
    let min_w = locked_min_w(ratio, max_w, max_h);
    if width < min_w {
        width = min_w;
        height = width / ratio;
        if height > max_h {
            height = max_h;
            width = (height * ratio).min(max_w);
            height = width / ratio;
        }
    }
    (width, height)
}

fn place_crop(x: f32, y: f32, w: f32, h: f32) -> Crop {
    let w = w.clamp(0.0, 1.0);
    let h = h.clamp(0.0, 1.0);
    Crop {
        x: x.clamp(0.0, (1.0 - w).max(0.0)),
        y: y.clamp(0.0, (1.0 - h).max(0.0)),
        w,
        h,
    }
}

fn locked_axis(origin_start: f32, origin_len: f32, pointer: f32, forward: bool) -> (f32, f32, f32) {
    if forward {
        (origin_start, 1.0 - origin_start, pointer - origin_start)
    } else {
        let anchor = origin_start + origin_len;
        (anchor, anchor, anchor - pointer)
    }
}

fn resize_locked_edge(
    origin: Crop,
    handle: Handle,
    pointer_x: f32,
    pointer_y: f32,
    ratio: f32,
) -> Crop {
    match handle {
        Handle::E | Handle::W => {
            let forward = handle == Handle::E;
            let (anchor, max_w, raw) = locked_axis(origin.x, origin.w, pointer_x, forward);
            let cy = origin.y + origin.h * 0.5;
            let (w, h) = clamp_locked_size(raw, ratio, max_w, axis_room(cy));
            place_crop(anchor_start(anchor, w, forward), cy - h * 0.5, w, h)
        }
        Handle::S | Handle::N => {
            let forward = handle == Handle::S;
            let (anchor, max_h, raw) = locked_axis(origin.y, origin.h, pointer_y, forward);
            let cx = origin.x + origin.w * 0.5;
            let (w, h) = clamp_locked_size(raw * ratio, ratio, axis_room(cx), max_h);
            place_crop(cx - w * 0.5, anchor_start(anchor, h, forward), w, h)
        }
        Handle::Ne | Handle::Nw | Handle::Se | Handle::Sw => origin,
    }
}

#[expect(
    clippy::many_single_char_names,
    reason = "crop coordinates use x, y, w, and h"
)]
fn resize_locked_corner(
    origin: Crop,
    handle: Handle,
    pointer_x: f32,
    pointer_y: f32,
    ratio: f32,
) -> Crop {
    let anchor_left = matches!(handle, Handle::Se | Handle::Ne);
    let anchor_top = matches!(handle, Handle::Se | Handle::Sw);
    let ax = if anchor_left {
        origin.x
    } else {
        origin.x + origin.w
    };
    let ay = if anchor_top {
        origin.y
    } else {
        origin.y + origin.h
    };
    let sign_x = if anchor_left { 1.0 } else { -1.0 };
    let sign_y = if anchor_top { 1.0 } else { -1.0 };
    let along_x = (pointer_x - ax) * sign_x;
    let along_y = (pointer_y - ay) * sign_y;
    let denom = ratio * ratio + 1.0;
    let t = (along_x * ratio + along_y) / denom;
    let max_w = if anchor_left { 1.0 - ax } else { ax };
    let max_h = if anchor_top { 1.0 - ay } else { ay };
    let (w, h) = clamp_locked_size(t * ratio, ratio, max_w, max_h);
    let x = if anchor_left { ax } else { ax - w };
    let y = if anchor_top { ay } else { ay - h };
    place_crop(x, y, w, h)
}
