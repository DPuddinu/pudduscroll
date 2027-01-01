use std::io::Cursor;
use std::path::{Path, PathBuf};

use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{ExtendedColorType, ImageEncoder, RgbImage, RgbaImage};

use super::{
    EncodedCanvas, ExportError, ExportFormat, ExportSettings, canvas_file_name, jpeg_quality_value,
};

#[must_use]
pub fn existing_export_files(
    dir: &Path,
    name: &str,
    format: ExportFormat,
    count: usize,
) -> Vec<String> {
    (0..count)
        .map(|index| canvas_file_name(name, index, format))
        .filter(|file_name| dir.join(file_name).is_file())
        .collect()
}

pub fn write_canvases(
    dir: &Path,
    name: &str,
    format: ExportFormat,
    canvases: &[EncodedCanvas],
) -> Result<(), ExportError> {
    for (index, canvas) in canvases.iter().enumerate() {
        write_replacing(
            &dir.join(canvas_file_name(name, index, format)),
            &canvas.bytes,
        )?;
    }
    Ok(())
}

fn write_replacing(path: &Path, bytes: &[u8]) -> Result<(), ExportError> {
    if !path.exists() {
        std::fs::write(path, bytes)?;
        return Ok(());
    }
    let backup = backup_path(path)?;
    std::fs::rename(path, &backup)?;
    if let Err(error) = std::fs::write(path, bytes) {
        if std::fs::rename(&backup, path).is_err() {
            return Err(ExportError::Io(std::io::Error::other(format!(
                "{error}; the previous file is at {}",
                backup.display()
            ))));
        }
        return Err(error.into());
    }
    if std::fs::remove_file(&backup).is_err() {
        let parked = std::env::temp_dir().join(backup.file_name().unwrap_or_default());
        if std::fs::rename(&backup, &parked).is_ok() {
            let _ = std::fs::remove_file(&parked);
        }
    }
    Ok(())
}

fn backup_path(path: &Path) -> Result<PathBuf, ExportError> {
    let name = path.file_name().map_or_else(
        || "export".to_string(),
        |file_name| file_name.to_string_lossy().into_owned(),
    );
    let dir = path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    for index in 0..100 {
        let candidate = dir.join(format!(".{name}.pudduscroll-old-{index}"));
        if !candidate.exists() {
            return Ok(candidate);
        }
    }
    Err(ExportError::Io(std::io::Error::other(
        "could not move the existing export aside",
    )))
}

pub(super) fn encode_rendered(
    img: &RgbaImage,
    settings: ExportSettings,
) -> Result<Vec<u8>, ExportError> {
    match settings.format {
        ExportFormat::Png => encode_png(img),
        ExportFormat::Jpeg => encode_jpeg(img, jpeg_quality_value(settings.quality)),
    }
}

fn encode_png(img: &RgbaImage) -> Result<Vec<u8>, ExportError> {
    if fully_opaque(img) {
        let rgb = strip_alpha(img);
        return write_png(
            rgb.as_raw(),
            rgb.width(),
            rgb.height(),
            ExtendedColorType::Rgb8,
        );
    }
    write_png(
        img.as_raw(),
        img.width(),
        img.height(),
        ExtendedColorType::Rgba8,
    )
}

fn write_png(
    data: &[u8],
    width: u32,
    height: u32,
    color: ExtendedColorType,
) -> Result<Vec<u8>, ExportError> {
    let mut buf = Cursor::new(Vec::new());
    PngEncoder::new_with_quality(&mut buf, CompressionType::Fast, FilterType::Sub)
        .write_image(data, width, height, color)?;
    Ok(buf.into_inner())
}

fn fully_opaque(img: &RgbaImage) -> bool {
    img.as_raw().chunks_exact(4).all(|pixel| pixel[3] == 255)
}

fn strip_alpha(img: &RgbaImage) -> RgbImage {
    let width = img.width();
    let height = img.height();
    let mut rgb = vec![0; width as usize * height as usize * 3];
    let mut dst = 0;
    for pixel in img.as_raw().chunks_exact(4) {
        rgb[dst] = pixel[0];
        rgb[dst + 1] = pixel[1];
        rgb[dst + 2] = pixel[2];
        dst += 3;
    }
    RgbImage::from_raw(width, height, rgb)
        .unwrap_or_else(|| RgbImage::from_pixel(width, height, image::Rgb([255, 255, 255])))
}

fn encode_jpeg(img: &RgbaImage, quality: u8) -> Result<Vec<u8>, ExportError> {
    let rgb = composite_on_white(img);
    let width = u16::try_from(rgb.width()).map_err(|_error| {
        ExportError::Encode(format!("width {} is above the JPEG limit", rgb.width()))
    })?;
    let height = u16::try_from(rgb.height()).map_err(|_error| {
        ExportError::Encode(format!("height {} is above the JPEG limit", rgb.height()))
    })?;
    let mut buf = Vec::new();
    jpeg_encoder::Encoder::new(&mut buf, quality.clamp(1, 100))
        .encode(rgb.as_raw(), width, height, jpeg_encoder::ColorType::Rgb)
        .map_err(|error| ExportError::Encode(error.to_string()))?;
    Ok(buf)
}

fn composite_on_white(img: &RgbaImage) -> RgbImage {
    let width = img.width();
    let height = img.height();
    let src = img.as_raw();
    let mut rgb = vec![0; width as usize * height as usize * 3];
    let mut src_index = 0;
    let mut dst_index = 0;
    while src_index + 3 < src.len() {
        let alpha = src[src_index + 3];
        if alpha == 255 {
            rgb[dst_index] = src[src_index];
            rgb[dst_index + 1] = src[src_index + 1];
            rgb[dst_index + 2] = src[src_index + 2];
        } else if alpha == 0 {
            rgb[dst_index] = 255;
            rgb[dst_index + 1] = 255;
            rgb[dst_index + 2] = 255;
        } else {
            let covered = f32::from(alpha) / 255.0;
            let open = 1.0 - covered;
            let channel = |value: u8| (f32::from(value) * covered + 255.0 * open).round() as u8;
            rgb[dst_index] = channel(src[src_index]);
            rgb[dst_index + 1] = channel(src[src_index + 1]);
            rgb[dst_index + 2] = channel(src[src_index + 2]);
        }
        src_index += 4;
        dst_index += 3;
    }
    RgbImage::from_raw(width, height, rgb)
        .unwrap_or_else(|| RgbImage::from_pixel(width, height, image::Rgb([255, 255, 255])))
}
