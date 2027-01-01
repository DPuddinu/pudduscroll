mod border;
mod raster;

use std::collections::HashMap;
use std::sync::Arc;

use image::imageops::thumbnail;
use image::{Rgba, RgbaImage};

use crate::{Document, Frame, FrameId, Layout, Photo, PhotoId, cover_fit};

use border::{paint_frame_border, paint_rotated_border};
use raster::{blit, paint_rotated};

pub type ImageMap = HashMap<PhotoId, Arc<RgbaImage>>;
pub type FrameImages = HashMap<FrameId, Arc<RgbaImage>>;

pub const PROXY_LONG_EDGE: u32 = 1280;

#[must_use]
pub fn shrink_long_edge(image: RgbaImage, max_edge: u32) -> RgbaImage {
    let width = image.width();
    let height = image.height();
    let long = width.max(height);
    let max_edge = max_edge.max(1);
    if long <= max_edge || width == 0 || height == 0 {
        return image;
    }
    let scale = max_edge as f32 / long as f32;
    let target_w = ((width as f32 * scale).round() as u32).max(1);
    let target_h = ((height as f32 * scale).round() as u32).max(1);
    thumbnail(&image, target_w, target_h)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClippedRegion {
    pub dest: [f32; 4],
    pub src: [f32; 4],
}

#[must_use]
pub fn clip_photo_to_canvas(photo: &Photo, canvas: usize, ratio: f32) -> Option<ClippedRegion> {
    let height = photo.height(ratio);
    if photo.w <= 1e-6 || height <= 1e-6 {
        return None;
    }
    let photo_right = photo.x + photo.w;
    let photo_bottom = photo.y + height;
    let canvas_x0 = canvas as f32;
    let canvas_x1 = canvas_x0 + 1.0;
    let ix0 = photo.x.max(canvas_x0);
    let iy0 = photo.y.max(0.0);
    let ix1 = photo_right.min(canvas_x1);
    let iy1 = photo_bottom.min(1.0);
    if ix1 - ix0 <= 1e-5 || iy1 - iy0 <= 1e-5 {
        return None;
    }
    let u0 = (ix0 - photo.x) / photo.w;
    let u1 = (ix1 - photo.x) / photo.w;
    let v0 = (iy0 - photo.y) / height;
    let v1 = (iy1 - photo.y) / height;
    let crop = photo.crop;
    let image_w = photo.image_width as f32;
    let image_h = photo.image_height as f32;
    Some(ClippedRegion {
        dest: [ix0 - canvas_x0, iy0, ix1 - ix0, iy1 - iy0],
        src: [
            (crop.x + u0 * crop.w) * image_w,
            (crop.y + v0 * crop.h) * image_h,
            (u1 - u0) * crop.w * image_w,
            (v1 - v0) * crop.h * image_h,
        ],
    })
}

#[must_use]
pub fn render_canvas(
    doc: &Document,
    canvas: usize,
    images: &ImageMap,
    dest_width: u32,
) -> RgbaImage {
    let (width, height) = doc.ratio.export_size(dest_width);
    let mut output = RgbaImage::from_pixel(width, height, Rgba([255, 255, 255, 255]));
    if canvas >= doc.canvas_count {
        return output;
    }
    let ratio = doc.ratio.value();
    let mut photos: Vec<&Photo> = doc.photos.iter().collect();
    photos.sort_by_key(|photo| photo.z);
    for photo in photos {
        let Some(image) = images.get(&photo.id) else {
            continue;
        };
        let Some(region) = clip_photo_to_canvas(photo, canvas, ratio) else {
            continue;
        };
        blit(
            &mut output,
            image,
            &region,
            photo.image_width,
            photo.image_height,
            false,
            false,
        );
    }
    output
}

#[must_use]
pub fn clip_frame_to_canvas(frame: &Frame, canvas: usize, ratio: f32) -> Option<ClippedRegion> {
    let photo = frame.photo.as_ref()?;
    let fit = cover_fit(frame, ratio)?;
    if fit.w <= 1.0e-6 || fit.h <= 1.0e-6 || frame.w <= 1.0e-6 || frame.h <= 1.0e-6 {
        return None;
    }
    let canvas_x0 = canvas as f32;
    let canvas_x1 = canvas_x0 + 1.0;
    let ix0 = fit.x.max(frame.x).max(canvas_x0);
    let iy0 = fit.y.max(frame.y).max(0.0);
    let ix1 = (fit.x + fit.w).min(frame.x + frame.w).min(canvas_x1);
    let iy1 = (fit.y + fit.h).min(frame.y + frame.h).min(1.0);
    if ix1 - ix0 <= 1.0e-5 || iy1 - iy0 <= 1.0e-5 {
        return None;
    }
    let u0 = (ix0 - fit.x) / fit.w;
    let u1 = (ix1 - fit.x) / fit.w;
    let v0 = (iy0 - fit.y) / fit.h;
    let v1 = (iy1 - fit.y) / fit.h;
    let (u0, u1) = if photo.flip_x {
        (1.0 - u1, 1.0 - u0)
    } else {
        (u0, u1)
    };
    let (v0, v1) = if photo.flip_y {
        (1.0 - v1, 1.0 - v0)
    } else {
        (v0, v1)
    };
    let crop = photo.crop;
    let image_w = photo.image_width as f32;
    let image_h = photo.image_height as f32;
    Some(ClippedRegion {
        dest: [ix0 - canvas_x0, iy0, ix1 - ix0, iy1 - iy0],
        src: [
            (crop.x + u0 * crop.w) * image_w,
            (crop.y + v0 * crop.h) * image_h,
            (u1 - u0) * crop.w * image_w,
            (v1 - v0) * crop.h * image_h,
        ],
    })
}

#[must_use]
pub fn frame_intersects_canvas(frame: &Frame, canvas: usize, ratio: f32) -> bool {
    let left_edge = canvas as f32;
    let right_edge = (canvas + 1) as f32;
    if frame.rotation.abs() <= 1.0e-4 {
        frame.x < right_edge && frame.x + frame.w > left_edge
    } else {
        let cx = frame.x + frame.w * 0.5;
        let rx = 0.5 * frame.w.hypot(frame.h / ratio.max(1.0e-4));
        cx - rx < right_edge && cx + rx > left_edge
    }
}

#[must_use]
pub fn render_layout(
    layout: &Layout,
    canvas: usize,
    images: &FrameImages,
    dest_width: u32,
) -> RgbaImage {
    let (width, height) = layout.ratio.export_size(dest_width);
    let mut output = RgbaImage::from_pixel(width, height, Rgba([255, 255, 255, 255]));
    if canvas >= layout.canvas_count {
        return output;
    }
    let ratio = layout.ratio.value();
    let mut frames: Vec<&Frame> = layout.frames.iter().collect();
    frames.sort_by_key(|frame| frame.z);
    for frame in frames {
        let Some(image) = images.get(&frame.id) else {
            continue;
        };
        let Some(photo) = frame.photo.as_ref() else {
            continue;
        };
        let spun = frame.rotation.abs() > 1.0e-4;
        if spun || photo.rotation.abs() > 1.0e-4 {
            paint_rotated(&mut output, image, frame, canvas, ratio);
        } else if let Some(region) = clip_frame_to_canvas(frame, canvas, ratio) {
            blit(
                &mut output,
                image,
                &region,
                photo.image_width,
                photo.image_height,
                photo.flip_x,
                photo.flip_y,
            );
        }
        if spun {
            paint_rotated_border(&mut output, frame, canvas, ratio);
        } else {
            paint_frame_border(&mut output, frame, canvas);
        }
    }
    output
}
