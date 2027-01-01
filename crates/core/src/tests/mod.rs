mod crop;
mod document;
mod export;
mod export_layout;
mod frame_geometry;
mod frame_rotation;
mod frame_zoom_flip;
mod layout_canvases;
mod layout_order;

use std::io::Cursor;
use std::sync::Arc;

use image::{ExtendedColorType, ImageEncoder, ImageFormat, Rgba, RgbaImage};

use super::*;

fn solid(width: u32, height: u32, pixel: [u8; 4]) -> RgbaImage {
    RgbaImage::from_pixel(width, height, Rgba(pixel))
}

fn noisy(width: u32, height: u32) -> RgbaImage {
    RgbaImage::from_fn(width, height, |x, y| {
        Rgba([
            (x.wrapping_mul(17).wrapping_add(y.wrapping_mul(29)) % 256) as u8,
            (x.wrapping_mul(43).wrapping_add(y.wrapping_mul(11)) % 256) as u8,
            (x.wrapping_mul(7).wrapping_add(y.wrapping_mul(53)) % 256) as u8,
            255,
        ])
    })
}

fn insert(images: &mut ImageMap, id: PhotoId, image: RgbaImage) {
    images.insert(id, Arc::new(image));
}

fn pixel(image: &RgbaImage, x: u32, y: u32) -> [u8; 4] {
    image.get_pixel(x, y).0
}

fn on_eighth(value: f32) -> bool {
    let nearest = (value / CANVAS_GRID_STEP).round() * CANVAS_GRID_STEP;
    (nearest - value).abs() < 1e-3
}

fn assert_crop_inside(crop: Crop) {
    assert!(crop.x >= -1e-3, "{crop:?}");
    assert!(crop.y >= -1e-3, "{crop:?}");
    assert!(crop.x + crop.w <= 1.0 + 1e-3, "{crop:?}");
    assert!(crop.y + crop.h <= 1.0 + 1e-3, "{crop:?}");
    assert!(crop.w > 0.0 && crop.h > 0.0, "{crop:?}");
}

fn frame_at_is(layout: &Layout, x: f32, y: f32, id: FrameId) -> bool {
    layout.frame_at(x, y) == Some(id)
}

fn png_bytes(image: &RgbaImage) -> Vec<u8> {
    let mut bytes = Vec::new();
    image::DynamicImage::ImageRgba8(image.clone())
        .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
        .unwrap();
    bytes
}

fn jpeg_with_orientation(width: u32, height: u32, pixel: [u8; 4], orientation: u8) -> Vec<u8> {
    let rgb = image::DynamicImage::ImageRgba8(solid(width, height, pixel)).into_rgb8();
    let mut bytes = Vec::new();
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 90);
    let exif = [
        0x4d,
        0x4d,
        0x00,
        0x2a,
        0x00,
        0x00,
        0x00,
        0x08,
        0x00,
        0x01,
        0x01,
        0x12,
        0x00,
        0x03,
        0x00,
        0x00,
        0x00,
        0x01,
        0x00,
        orientation,
        0x00,
        0x00,
        0x00,
        0x00,
        0x00,
        0x00,
    ];
    encoder.set_exif_metadata(exif.to_vec()).unwrap();
    encoder
        .write_image(rgb.as_raw(), width, height, ExtendedColorType::Rgb8)
        .unwrap();
    bytes
}
