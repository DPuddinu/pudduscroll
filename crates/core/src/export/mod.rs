mod encode;
mod layout;

pub use encode::{existing_export_files, write_canvases};
pub use layout::*;

use image::RgbaImage;

use crate::{DEFAULT_EXPORT_WIDTH, Document, ImageMap, render_canvas};

use encode::encode_rendered;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportFormat {
    Jpeg,
    Png,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExportSettings {
    pub width: u32,
    pub quality: u8,
    pub format: ExportFormat,
}

impl Default for ExportSettings {
    fn default() -> Self {
        Self {
            width: DEFAULT_EXPORT_WIDTH,
            quality: 90,
            format: ExportFormat::Jpeg,
        }
    }
}

#[derive(Clone, Debug)]
pub struct EncodedCanvas {
    pub file_name: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug)]
pub struct Raster {
    pub width: u32,
    pub height: u32,
    pub proxy: RgbaImage,
}

#[derive(Debug)]
pub enum ExportError {
    Encode(String),
    Io(std::io::Error),
}

impl std::fmt::Display for ExportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ExportError::Encode(message) => f.write_str(message),
            ExportError::Io(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for ExportError {}

impl From<image::ImageError> for ExportError {
    fn from(value: image::ImageError) -> Self {
        ExportError::Encode(value.to_string())
    }
}

impl From<std::io::Error> for ExportError {
    fn from(value: std::io::Error) -> Self {
        ExportError::Io(value)
    }
}

#[must_use]
pub fn jpeg_quality_value(quality: u8) -> u8 {
    if quality >= 100 {
        return 100;
    }
    let t = quality as f32 / 99.0;
    (8.0 + t * 87.0).round().clamp(1.0, 100.0) as u8
}

#[must_use]
pub fn quality_description(quality: u8, format: ExportFormat) -> String {
    match format {
        ExportFormat::Png => "PNG (native quality)".to_string(),
        ExportFormat::Jpeg => format!("JPEG quality {}", jpeg_quality_value(quality)),
    }
}

#[must_use]
pub fn canvas_file_name(name: &str, index: usize, format: ExportFormat) -> String {
    let ext = match format {
        ExportFormat::Png => "png",
        ExportFormat::Jpeg => "jpg",
    };
    format!("{:02}-{}.{ext}", index + 1, export_stem(name))
}

fn breaks_file_name(ch: char) -> bool {
    ch.is_whitespace()
        || ch.is_control()
        || matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
}

fn export_stem(name: &str) -> String {
    let mut stem = String::new();
    let mut separator = false;
    for ch in name.chars() {
        if breaks_file_name(ch) {
            separator = !stem.is_empty();
            continue;
        }
        if separator {
            stem.push('_');
            separator = false;
        }
        stem.push(ch);
        if stem.len() >= 200 {
            break;
        }
    }
    while stem.ends_with('.') {
        stem.pop();
    }
    if stem.is_empty() {
        "pudduscroll".to_string()
    } else {
        stem
    }
}

#[must_use]
pub fn export_width(doc: &Document) -> u32 {
    let ratio = doc.ratio.value();
    let mut limit = f32::INFINITY;
    for photo in &doc.photos {
        let placed_h = photo.height(ratio);
        if photo.w <= 1e-6 || placed_h <= 1e-6 {
            continue;
        }
        let from_width = photo.image_width as f32 * photo.crop.w / photo.w;
        let from_height = ratio * (photo.image_height as f32 * photo.crop.h) / placed_h;
        limit = limit.min(from_width).min(from_height);
    }
    if !limit.is_finite() {
        return DEFAULT_EXPORT_WIDTH;
    }
    limit.floor().max(1.0) as u32
}

pub fn export_canvases(
    doc: &Document,
    images: &ImageMap,
    settings: ExportSettings,
) -> Result<Vec<EncodedCanvas>, ExportError> {
    let mut canvases = Vec::with_capacity(doc.canvas_count);
    for index in 0..doc.canvas_count {
        let rendered = render_canvas(doc, index, images, settings.width);
        canvases.push(EncodedCanvas {
            file_name: canvas_file_name("", index, settings.format),
            bytes: encode_rendered(&rendered, settings)?,
        });
    }
    Ok(canvases)
}

pub fn estimate_total_bytes(
    doc: &Document,
    images: &ImageMap,
    settings: ExportSettings,
) -> Result<u64, ExportError> {
    let canvases = export_canvases(doc, images, settings)?;
    Ok(canvases
        .iter()
        .map(|canvas| canvas.bytes.len() as u64)
        .sum())
}
