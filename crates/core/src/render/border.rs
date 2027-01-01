use image::{Rgba, RgbaImage};

use crate::{Frame, border_thickness, frame_local, frame_world};

pub(super) fn paint_frame_border(dest: &mut RgbaImage, frame: &Frame, canvas: usize) {
    if frame.border <= 1.0e-4 || frame.photo.is_none() {
        return;
    }
    let dest_w = dest.width() as f32;
    let dest_h = dest.height() as f32;
    let left = (frame.x - canvas as f32) * dest_w;
    let top = frame.y * dest_h;
    let right = left + frame.w * dest_w;
    let bottom = top + frame.h * dest_h;
    let thickness = border_thickness(frame.border, dest_w, dest_h);
    if thickness <= 0.5 {
        return;
    }
    let color = frame.border_color;
    let x0 = left.floor().max(0.0) as u32;
    let y0 = top.floor().max(0.0) as u32;
    let x1 = right.ceil().min(dest_w) as u32;
    let y1 = bottom.ceil().min(dest_h) as u32;
    let reach = (thickness + 1.0).ceil().max(1.0) as u32;
    let band_left = x0.saturating_add(reach).min(x1);
    let band_right = x1.saturating_sub(reach).max(band_left);
    let band_top = y0.saturating_add(reach).min(y1);
    let band_bottom = y1.saturating_sub(reach).max(band_top);
    for y in y0..y1 {
        let rows = if (band_top..band_bottom).contains(&y) {
            [x0..band_left, band_right..x1]
        } else {
            [x0..x1, x0..x0]
        };
        for x in rows.into_iter().flatten() {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            if px < left || py < top || px > right || py > bottom {
                continue;
            }
            let inset = (px - left).min(right - px).min(py - top).min(bottom - py);
            let coverage = (thickness + 0.5 - inset).clamp(0.0, 1.0);
            if coverage <= 0.0 {
                continue;
            }
            if coverage >= 1.0 {
                dest.put_pixel(x, y, Rgba(color));
                continue;
            }
            let image = dest.get_pixel(x, y).0;
            dest.put_pixel(x, y, mix_border(image, color, coverage));
        }
    }
}

fn mix_border(image: [u8; 4], color: [u8; 4], coverage: f32) -> Rgba<u8> {
    let mix = |image: u8, color: u8| -> u8 {
        (f32::from(color) * coverage + f32::from(image) * (1.0 - coverage)).round() as u8
    };
    Rgba([
        mix(image[0], color[0]),
        mix(image[1], color[1]),
        mix(image[2], color[2]),
        mix(image[3], color[3]),
    ])
}

pub(super) fn frame_bounds(frame: &Frame, ratio: f32) -> (f32, f32, f32, f32) {
    if frame.rotation.abs() <= 1.0e-4 {
        return (frame.x, frame.y, frame.x + frame.w, frame.y + frame.h);
    }
    let corners = [
        (frame.x, frame.y),
        (frame.x + frame.w, frame.y),
        (frame.x + frame.w, frame.y + frame.h),
        (frame.x, frame.y + frame.h),
    ];
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for (x, y) in corners {
        let (world_x, world_y) = frame_world(frame, ratio, x, y);
        min_x = min_x.min(world_x);
        min_y = min_y.min(world_y);
        max_x = max_x.max(world_x);
        max_y = max_y.max(world_y);
    }
    (min_x, min_y, max_x, max_y)
}

pub(super) fn paint_rotated_border(dest: &mut RgbaImage, frame: &Frame, canvas: usize, ratio: f32) {
    if frame.border <= 1.0e-4 || frame.photo.is_none() {
        return;
    }
    let dest_w = dest.width();
    let dest_h = dest.height();
    let thickness = border_thickness(frame.border, dest_w as f32, dest_h as f32);
    if thickness <= 0.5 {
        return;
    }
    let (min_x, min_y, max_x, max_y) = frame_bounds(frame, ratio);
    let canvas_x = canvas as f32;
    let x0 = min_x.max(canvas_x);
    let y0 = min_y.max(0.0);
    let x1 = max_x.min(canvas_x + 1.0);
    let y1 = max_y.min(1.0);
    if x1 - x0 <= 1.0e-5 || y1 - y0 <= 1.0e-5 {
        return;
    }
    let px0 = (((x0 - canvas_x) * dest_w as f32).floor().max(0.0) as u32).min(dest_w);
    let py0 = ((y0 * dest_h as f32).floor().max(0.0) as u32).min(dest_h);
    let px1 = (((x1 - canvas_x) * dest_w as f32).ceil() as u32).min(dest_w);
    let py1 = ((y1 * dest_h as f32).ceil() as u32).min(dest_h);
    let right = frame.x + frame.w;
    let bottom = frame.y + frame.h;
    let color = frame.border_color;
    for py in py0..py1 {
        let ly = (py as f32 + 0.5) / dest_h as f32;
        for px in px0..px1 {
            let lx = canvas_x + (px as f32 + 0.5) / dest_w as f32;
            let (fx, fy) = frame_local(frame, ratio, lx, ly);
            if fx < frame.x || fy < frame.y || fx > right || fy > bottom {
                continue;
            }
            let inset = ((fx - frame.x) * dest_w as f32)
                .min((right - fx) * dest_w as f32)
                .min((fy - frame.y) * dest_h as f32)
                .min((bottom - fy) * dest_h as f32);
            let coverage = (thickness + 0.5 - inset).clamp(0.0, 1.0);
            if coverage <= 0.0 {
                continue;
            }
            if coverage >= 1.0 {
                dest.put_pixel(px, py, Rgba(color));
                continue;
            }
            let image = dest.get_pixel(px, py).0;
            dest.put_pixel(px, py, mix_border(image, color, coverage));
        }
    }
}
