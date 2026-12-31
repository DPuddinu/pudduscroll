use crate::{Frame, normalize_rotation};

#[must_use]
pub fn frame_local(frame: &Frame, canvas_ratio: f32, x: f32, y: f32) -> (f32, f32) {
    let center_x = frame.x + frame.w * 0.5;
    let center_y = frame.y + frame.h * 0.5;
    unrotate_about(center_x, center_y, frame.rotation, canvas_ratio, x, y)
}

#[must_use]
pub fn frame_world(frame: &Frame, canvas_ratio: f32, x: f32, y: f32) -> (f32, f32) {
    let center_x = frame.x + frame.w * 0.5;
    let center_y = frame.y + frame.h * 0.5;
    let ratio = canvas_ratio.max(1.0e-4);
    let dx = (x - center_x) * ratio;
    let dy = y - center_y;
    let (sin, cos) = frame.rotation.sin_cos();
    let world_x = dx * cos - dy * sin;
    let world_y = dx * sin + dy * cos;
    (center_x + world_x / ratio, center_y + world_y)
}

#[must_use]
pub fn unrotate_about(
    center_x: f32,
    center_y: f32,
    rotation: f32,
    canvas_ratio: f32,
    x: f32,
    y: f32,
) -> (f32, f32) {
    let ratio = canvas_ratio.max(1.0e-4);
    let dx = (x - center_x) * ratio;
    let dy = y - center_y;
    let (sin, cos) = rotation.sin_cos();
    let local_x = dx * cos + dy * sin;
    let local_y = -dx * sin + dy * cos;
    (center_x + local_x / ratio, center_y + local_y)
}

#[must_use]
pub fn frame_rotation_from_pointer(frame: &Frame, canvas_ratio: f32, x: f32, y: f32) -> f32 {
    pointer_angle_from_center(frame, canvas_ratio, x, y, frame.rotation)
}

pub(crate) fn point_in_frame(frame: &Frame, canvas_ratio: f32, x: f32, y: f32) -> bool {
    let (local_x, local_y) = frame_local(frame, canvas_ratio, x, y);
    local_x >= frame.x
        && local_x <= frame.x + frame.w
        && local_y >= frame.y
        && local_y <= frame.y + frame.h
}

#[must_use]
pub fn photo_local(frame: &Frame, canvas_ratio: f32, x: f32, y: f32) -> (f32, f32) {
    let angle = frame.photo.as_ref().map_or(0.0, |photo| photo.rotation);
    let cx = frame.x + frame.w * 0.5;
    let cy = frame.y + frame.h * 0.5;
    unrotate_about(cx, cy, angle, canvas_ratio, x, y)
}

#[must_use]
pub fn rotation_from_pointer(frame: &Frame, canvas_ratio: f32, x: f32, y: f32) -> f32 {
    let fallback = frame.photo.as_ref().map_or(0.0, |photo| photo.rotation);
    pointer_angle_from_center(frame, canvas_ratio, x, y, fallback)
}

fn pointer_angle_from_center(
    frame: &Frame,
    canvas_ratio: f32,
    x: f32,
    y: f32,
    fallback: f32,
) -> f32 {
    let cx = frame.x + frame.w * 0.5;
    let cy = frame.y + frame.h * 0.5;
    let ratio = canvas_ratio.max(1.0e-4);
    let dx = (x - cx) * ratio;
    let dy = y - cy;
    if dx * dx + dy * dy < 1.0e-8 {
        return fallback;
    }
    normalize_rotation(dx.atan2(-dy))
}
