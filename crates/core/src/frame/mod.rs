mod cover;
mod editing;
mod geometry;
mod layout;

pub use cover::*;
pub use geometry::*;
pub use layout::*;

use crate::{Crop, CropPreset};

pub const MIN_PHOTO_ZOOM: f32 = 1.0;
pub const MAX_PHOTO_ZOOM: f32 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FrameId(pub u64);

#[derive(Clone, Debug, PartialEq)]
pub struct FramePhoto {
    pub name: String,
    pub image_width: u32,
    pub image_height: u32,
    pub pan_x: f32,
    pub pan_y: f32,
    pub zoom: f32,
    pub crop: Crop,
    pub preset: CropPreset,
    pub rotation: f32,
    pub flip_x: bool,
    pub flip_y: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    Clockwise,
    Counterclockwise,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flip {
    Horizontal,
    Vertical,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub id: FrameId,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub rotation: f32,
    pub z: i32,
    pub border: f32,
    pub border_color: [u8; 4],
    pub photo: Option<FramePhoto>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoverFit {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[must_use]
pub fn clamp_photo_zoom(zoom: f32) -> f32 {
    if zoom.is_nan() {
        MIN_PHOTO_ZOOM
    } else {
        zoom.clamp(MIN_PHOTO_ZOOM, MAX_PHOTO_ZOOM)
    }
}

#[must_use]
pub fn border_thickness(border: f32, canvas_width: f32, canvas_height: f32) -> f32 {
    let span = canvas_width.max(0.0).min(canvas_height.max(0.0));
    border.clamp(0.0, 1.0) * 0.2 * span
}

#[must_use]
pub fn frame_pixel_aspect(w: f32, h: f32, canvas_ratio: f32) -> f32 {
    (w / h.max(1.0e-6)) * canvas_ratio
}

#[must_use]
pub fn normalize_rotation(radians: f32) -> f32 {
    if !radians.is_finite() {
        return 0.0;
    }
    let tau = std::f32::consts::TAU;
    let mut angle = radians.rem_euclid(tau);
    if angle > std::f32::consts::PI {
        angle -= tau;
    }
    if angle.abs() <= 1.0e-5 { 0.0 } else { angle }
}
