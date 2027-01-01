use fast_image_resize::images::{Image, ImageRef};
use fast_image_resize::{PixelType, ResizeAlg, ResizeOptions, Resizer};
use image::RgbaImage;
use image::imageops::{
    FilterType, crop_imm, flip_horizontal_in_place, flip_vertical_in_place, overlay, resize,
};

use crate::{Frame, cover_fit, frame_local};

use super::ClippedRegion;
use super::border::frame_bounds;

pub(super) fn paint_rotated(
    dest: &mut RgbaImage,
    src: &RgbaImage,
    frame: &Frame,
    canvas: usize,
    ratio: f32,
) {
    let Some(photo) = frame.photo.as_ref() else {
        return;
    };
    let Some(fit) = cover_fit(frame, ratio) else {
        return;
    };
    if fit.w <= 1.0e-6 || fit.h <= 1.0e-6 || src.width() == 0 || src.height() == 0 {
        return;
    }
    let dest_w = dest.width();
    let dest_h = dest.height();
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
    let image_w = src.width() as f32;
    let image_h = src.height() as f32;
    let src_w = src.width();
    let src_h = src.height();
    let (sin, cos) = photo.rotation.sin_cos();
    let center_x = frame.x + frame.w * 0.5;
    let center_y = frame.y + frame.h * 0.5;
    let canvas_ratio = ratio.max(1.0e-4);
    let frame_right = frame.x + frame.w;
    let frame_bottom = frame.y + frame.h;
    let crop = photo.crop;
    let src_raw = src.as_raw();
    let dest_stride = dest_w as usize * 4;
    let dest_raw = dest.as_mut();
    for py in py0..py1 {
        let row = py as usize * dest_stride;
        let ly = (py as f32 + 0.5) / dest_h as f32;
        for px in px0..px1 {
            let lx = canvas_x + (px as f32 + 0.5) / dest_w as f32;
            let (fx, fy) = frame_local(frame, ratio, lx, ly);
            if fx < frame.x || fy < frame.y || fx > frame_right || fy > frame_bottom {
                continue;
            }
            let dx = (fx - center_x) * canvas_ratio;
            let dy = fy - center_y;
            let local_x = center_x + (dx * cos + dy * sin) / canvas_ratio;
            let local_y = center_y - dx * sin + dy * cos;
            let u = (local_x - fit.x) / fit.w;
            let v = (local_y - fit.y) / fit.h;
            if !(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v) {
                continue;
            }
            let u = if photo.flip_x { 1.0 - u } else { u };
            let v = if photo.flip_y { 1.0 - v } else { v };
            let sx = (crop.x + u * crop.w) * image_w;
            let sy = (crop.y + v * crop.h) * image_h;
            let sampled = sample_bilinear(src_raw, src_w, src_h, sx, sy);
            let offset = row + px as usize * 4;
            let blended = over(
                [
                    dest_raw[offset],
                    dest_raw[offset + 1],
                    dest_raw[offset + 2],
                    dest_raw[offset + 3],
                ],
                sampled,
            );
            dest_raw[offset..offset + 4].copy_from_slice(&blended);
        }
    }
}

fn sample_bilinear(src: &[u8], width: u32, height: u32, x: f32, y: f32) -> [u8; 4] {
    let max_x = width.saturating_sub(1) as f32;
    let max_y = height.saturating_sub(1) as f32;
    let x = x.clamp(0.0, max_x);
    let y = y.clamp(0.0, max_y);
    let x0 = x.floor() as u32;
    let y0 = y.floor() as u32;
    let x1 = (x0 + 1).min(width - 1);
    let y1 = (y0 + 1).min(height - 1);
    let tx = x - x0 as f32;
    let ty = y - y0 as f32;
    let stride = width as usize * 4;
    let at = |px: u32, py: u32| {
        let index = py as usize * stride + px as usize * 4;
        [src[index], src[index + 1], src[index + 2], src[index + 3]]
    };
    let p00 = at(x0, y0);
    let p10 = at(x1, y0);
    let p01 = at(x0, y1);
    let p11 = at(x1, y1);
    let mut out = [0; 4];
    let inverse_x = 1.0 - tx;
    let inverse_y = 1.0 - ty;
    for (channel, slot) in out.iter_mut().enumerate() {
        let top = p00[channel] as f32 * inverse_x + p10[channel] as f32 * tx;
        let bottom = p01[channel] as f32 * inverse_x + p11[channel] as f32 * tx;
        *slot = (top * inverse_y + bottom * ty).round().clamp(0.0, 255.0) as u8;
    }
    out
}

fn over(dst: [u8; 4], src: [u8; 4]) -> [u8; 4] {
    let src_a = src[3] as f32 / 255.0;
    if src_a >= 1.0 {
        return src;
    }
    if src_a <= 0.0 {
        return dst;
    }
    let dst_a = dst[3] as f32 / 255.0;
    let out_a = src_a + dst_a * (1.0 - src_a);
    let channel = |src_channel: u8, dst_channel: u8| {
        ((src_channel as f32 * src_a + dst_channel as f32 * dst_a * (1.0 - src_a))
            / out_a.max(1.0e-4))
        .round()
        .clamp(0.0, 255.0) as u8
    };
    [
        channel(src[0], dst[0]),
        channel(src[1], dst[1]),
        channel(src[2], dst[2]),
        (out_a * 255.0).round().clamp(0.0, 255.0) as u8,
    ]
}

pub(super) fn blit(
    dest: &mut RgbaImage,
    src: &RgbaImage,
    region: &ClippedRegion,
    space_w: u32,
    space_h: u32,
    flip_x: bool,
    flip_y: bool,
) {
    let dest_w = dest.width() as f32;
    let dest_h = dest.height() as f32;
    let x0 = (region.dest[0] * dest_w).round() as i32;
    let y0 = (region.dest[1] * dest_h).round() as i32;
    let x1 = ((region.dest[0] + region.dest[2]) * dest_w).round() as i32;
    let y1 = ((region.dest[1] + region.dest[3]) * dest_h).round() as i32;
    let x0 = x0.clamp(0, dest.width() as i32);
    let y0 = y0.clamp(0, dest.height() as i32);
    let x1 = x1.clamp(x0, dest.width() as i32);
    let y1 = y1.clamp(y0, dest.height() as i32);
    let rw = (x1 - x0) as u32;
    let rh = (y1 - y0) as u32;
    if rw == 0 || rh == 0 || src.width() == 0 || src.height() == 0 {
        return;
    }
    let scale_x = src.width() as f32 / space_w.max(1) as f32;
    let scale_y = src.height() as f32 / space_h.max(1) as f32;
    let origin_x = region.src[0] * scale_x;
    let origin_y = region.src[1] * scale_y;
    let max_w = src.width() as f32;
    let max_h = src.height() as f32;
    let sx = origin_x.clamp(0.0, max_w - 1.0);
    let sy = origin_y.clamp(0.0, max_h - 1.0);
    let sx1 = (origin_x + region.src[2] * scale_x).clamp(sx + 1.0, max_w);
    let sy1 = (origin_y + region.src[3] * scale_y).clamp(sy + 1.0, max_h);
    let src_x = sx.floor() as u32;
    let src_y = sy.floor() as u32;
    let src_w = ((sx1.ceil() as u32).saturating_sub(src_x))
        .max(1)
        .min(src.width() - src_x);
    let src_h = ((sy1.ceil() as u32).saturating_sub(src_y))
        .max(1)
        .min(src.height() - src_y);
    if src_w == rw && src_h == rh && !flip_x && !flip_y {
        overlay(
            dest,
            &*crop_imm(src, src_x, src_y, src_w, src_h),
            x0 as i64,
            y0 as i64,
        );
        return;
    }
    let mut painted = if src_w == rw && src_h == rh {
        crop_imm(src, src_x, src_y, src_w, src_h).to_image()
    } else {
        let cropped = if src_x == 0 && src_y == 0 && src_w == src.width() && src_h == src.height() {
            None
        } else {
            Some(crop_imm(src, src_x, src_y, src_w, src_h).to_image())
        };
        let source = cropped.as_ref().unwrap_or(src);
        scale_image(source, rw, rh)
    };
    if flip_x {
        flip_horizontal_in_place(&mut painted);
    }
    if flip_y {
        flip_vertical_in_place(&mut painted);
    }
    if painted
        .as_raw()
        .chunks_exact(4)
        .all(|pixel| pixel[3] == 255)
    {
        copy_opaque(dest, &painted, x0 as u32, y0 as u32);
    } else {
        overlay(dest, &painted, x0 as i64, y0 as i64);
    }
}

fn scale_image(src: &RgbaImage, width: u32, height: u32) -> RgbaImage {
    let fallback = || resize(src, width, height, FilterType::Triangle);
    let Ok(view) = ImageRef::new(src.width(), src.height(), src.as_raw(), PixelType::U8x4) else {
        return fallback();
    };
    let mut dest = Image::new(width, height, PixelType::U8x4);
    let options = ResizeOptions::new()
        .resize_alg(ResizeAlg::Convolution(
            fast_image_resize::FilterType::Bilinear,
        ))
        .use_alpha(false);
    if Resizer::new().resize(&view, &mut dest, &options).is_err() {
        return fallback();
    }
    RgbaImage::from_raw(width, height, dest.into_vec()).unwrap_or_else(fallback)
}

fn copy_opaque(dest: &mut RgbaImage, src: &RgbaImage, x: u32, y: u32) {
    let dest_width = dest.width() as usize;
    let row_bytes = src.width() as usize * 4;
    let src_raw = src.as_raw();
    let dest_raw = dest.as_mut();
    for row in 0..src.height() as usize {
        let src_offset = row * row_bytes;
        let dest_offset = ((y as usize + row) * dest_width + x as usize) * 4;
        dest_raw[dest_offset..dest_offset + row_bytes]
            .copy_from_slice(&src_raw[src_offset..src_offset + row_bytes]);
    }
}
