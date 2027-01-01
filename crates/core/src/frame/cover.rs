use crate::DEFAULT_EXPORT_WIDTH;
use crate::frame_math::{frame_local, photo_local};

use super::{CoverFit, Frame, Layout, MIN_PHOTO_ZOOM, clamp_photo_zoom};

struct CoverSize {
    image_w: f32,
    image_h: f32,
    bounds_w: f32,
    bounds_h: f32,
}

fn cover_size(frame: &Frame, canvas_ratio: f32) -> Option<CoverSize> {
    let photo = frame.photo.as_ref()?;
    let ratio = canvas_ratio.max(1.0e-4);
    let aspect = photo
        .crop
        .pixel_aspect(photo.image_width, photo.image_height)
        .max(1.0e-4);
    let (sin, cos) = photo.rotation.sin_cos();
    let frame_px_w = frame.w.max(1.0e-4) * ratio;
    let frame_px_h = frame.h.max(1.0e-4);
    let bounds_px_w = frame_px_w * cos.abs() + frame_px_h * sin.abs();
    let bounds_px_h = frame_px_w * sin.abs() + frame_px_h * cos.abs();
    let image_px_w = bounds_px_w.max(bounds_px_h * aspect) * clamp_photo_zoom(photo.zoom);
    Some(CoverSize {
        image_w: image_px_w / ratio,
        image_h: image_px_w / aspect,
        bounds_w: bounds_px_w / ratio,
        bounds_h: bounds_px_h,
    })
}

#[must_use]
pub fn displayed_cover(frame: &Frame, canvas_ratio: f32) -> Option<(f32, f32)> {
    let size = cover_size(frame, canvas_ratio)?;
    Some((size.image_w, size.image_h))
}

#[must_use]
pub fn cover_fit(frame: &Frame, canvas_ratio: f32) -> Option<CoverFit> {
    let photo = frame.photo.as_ref()?;
    let size = cover_size(frame, canvas_ratio)?;
    let cx = frame.x + frame.w * 0.5;
    let cy = frame.y + frame.h * 0.5;
    let slack_x = (size.image_w - size.bounds_w).max(0.0);
    let slack_y = (size.image_h - size.bounds_h).max(0.0);
    Some(CoverFit {
        x: cx - size.bounds_w * 0.5 - photo.pan_x.clamp(0.0, 1.0) * slack_x,
        y: cy - size.bounds_h * 0.5 - photo.pan_y.clamp(0.0, 1.0) * slack_y,
        w: size.image_w,
        h: size.image_h,
    })
}

#[must_use]
pub fn cover_contains_frame(frame: &Frame, canvas_ratio: f32) -> bool {
    let Some(fit) = cover_fit(frame, canvas_ratio) else {
        return true;
    };
    let corners = [
        (frame.x, frame.y),
        (frame.x + frame.w, frame.y),
        (frame.x, frame.y + frame.h),
        (frame.x + frame.w, frame.y + frame.h),
    ];
    corners.into_iter().all(|(x, y)| {
        let (local_x, local_y) = photo_local(frame, canvas_ratio, x, y);
        local_x >= fit.x - 1.0e-3
            && local_y >= fit.y - 1.0e-3
            && local_x <= fit.x + fit.w + 1.0e-3
            && local_y <= fit.y + fit.h + 1.0e-3
    })
}

pub(super) fn zoom_about(
    frame: &Frame,
    canvas_ratio: f32,
    x: f32,
    y: f32,
    factor: f32,
) -> (f32, f32, f32) {
    let Some(photo) = frame.photo.as_ref() else {
        return (MIN_PHOTO_ZOOM, 0.5, 0.5);
    };
    let pan_x = photo.pan_x.clamp(0.0, 1.0);
    let pan_y = photo.pan_y.clamp(0.0, 1.0);
    let current = clamp_photo_zoom(photo.zoom);
    if !factor.is_finite() || factor <= 0.0 {
        return (current, pan_x, pan_y);
    }
    let next = clamp_photo_zoom(current * factor);
    if (next - current).abs() <= 1.0e-5 {
        return (current, pan_x, pan_y);
    }
    let Some(size) = cover_size(frame, canvas_ratio) else {
        return (next, pan_x, pan_y);
    };
    if size.image_w <= 1.0e-6 || size.image_h <= 1.0e-6 {
        return (next, pan_x, pan_y);
    }
    let (x, y) = frame_local(frame, canvas_ratio, x, y);
    let (local_x, local_y) = photo_local(frame, canvas_ratio, x, y);
    let cx = frame.x + frame.w * 0.5;
    let cy = frame.y + frame.h * 0.5;
    let slack_x = (size.image_w - size.bounds_w).max(0.0);
    let slack_y = (size.image_h - size.bounds_h).max(0.0);
    let image_x = cx - size.bounds_w * 0.5 - pan_x * slack_x;
    let image_y = cy - size.bounds_h * 0.5 - pan_y * slack_y;
    let mut u = (local_x - image_x) / size.image_w;
    let mut v = (local_y - image_y) / size.image_h;
    if !(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v) {
        u = 0.5;
        v = 0.5;
    }
    let scale = next / current;
    let new_w = size.image_w * scale;
    let new_h = size.image_h * scale;
    let new_x = image_x + u * (size.image_w - new_w);
    let new_y = image_y + v * (size.image_h - new_h);
    let new_slack_x = (new_w - size.bounds_w).max(0.0);
    let new_slack_y = (new_h - size.bounds_h).max(0.0);
    let pan_x = if new_slack_x <= 1.0e-5 {
        0.5
    } else {
        ((cx - size.bounds_w * 0.5 - new_x) / new_slack_x).clamp(0.0, 1.0)
    };
    let pan_y = if new_slack_y <= 1.0e-5 {
        0.5
    } else {
        ((cy - size.bounds_h * 0.5 - new_y) / new_slack_y).clamp(0.0, 1.0)
    };
    (next, pan_x, pan_y)
}

#[must_use]
pub fn pan_for_origin(frame: &Frame, canvas_ratio: f32, image_x: f32, image_y: f32) -> (f32, f32) {
    let Some(size) = cover_size(frame, canvas_ratio) else {
        return (0.5, 0.5);
    };
    let cx = frame.x + frame.w * 0.5;
    let cy = frame.y + frame.h * 0.5;
    let slack_x = (size.image_w - size.bounds_w).max(0.0);
    let slack_y = (size.image_h - size.bounds_h).max(0.0);
    let pan_x = if slack_x <= 1.0e-5 {
        0.5
    } else {
        ((cx - size.bounds_w * 0.5 - image_x) / slack_x).clamp(0.0, 1.0)
    };
    let pan_y = if slack_y <= 1.0e-5 {
        0.5
    } else {
        ((cy - size.bounds_h * 0.5 - image_y) / slack_y).clamp(0.0, 1.0)
    };
    (pan_x, pan_y)
}

#[must_use]
pub fn layout_export_width(layout: &Layout) -> u32 {
    let ratio = layout.ratio.value();
    let mut limit = f32::INFINITY;
    for frame in &layout.frames {
        let Some(photo) = &frame.photo else {
            continue;
        };
        let Some((width, height)) = displayed_cover(frame, ratio) else {
            continue;
        };
        if width <= 1.0e-6 || height <= 1.0e-6 {
            continue;
        }
        let from_width = photo.image_width as f32 * photo.crop.w / width;
        let from_height = ratio * (photo.image_height as f32 * photo.crop.h) / height;
        limit = limit.min(from_width).min(from_height);
    }
    if !limit.is_finite() {
        return DEFAULT_EXPORT_WIDTH;
    }
    limit.floor().max(1.0) as u32
}
