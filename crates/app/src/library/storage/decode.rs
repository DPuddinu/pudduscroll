use std::path::Path;
use std::sync::Arc;

use image::RgbaImage;
use pudduscroll_core::raster_from_bytes;

use super::library_directory;
use crate::library::{
    Blob, BlobBytes, COVER_THUMB_EDGE, DiskScope, ImageSource, LibraryPhoto, next_blob_uid,
};

pub fn load_blob(path: &Path) -> Result<Blob, String> {
    let bytes = crate::disk::read(path)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
    decode_blob(path, bytes, true)
}

pub(crate) fn load_blob_in_memory(path: &Path) -> Result<Blob, String> {
    let bytes = crate::disk::read(path)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
    decode_blob(path, bytes, false)
}

pub(crate) fn load_library_blob(path: &Path) -> Result<Blob, String> {
    let mut blob = load_blob_in_memory(path)?;
    blob.source = Some(path.to_string_lossy().to_string());
    Ok(blob)
}

pub(crate) fn load_library_photo(carousel_id: u64, photo: &LibraryPhoto) -> Result<Blob, String> {
    let path = library_directory()
        .join("images")
        .join(DiskScope::carousel(carousel_id).library_file(photo.id, &photo.ext));
    let mut blob = load_blob(&path)?;
    blob.name.clone_from(&photo.name);
    blob.source.clone_from(&photo.source);
    Ok(blob)
}

pub(crate) fn shrink_rgba(image: &RgbaImage, max_edge: u32) -> RgbaImage {
    let (w, h) = (image.width(), image.height());
    let edge = w.max(h);
    if edge <= max_edge || max_edge == 0 {
        return image.clone();
    }
    let scale = max_edge as f32 / edge as f32;
    let tw = ((w as f32 * scale).round() as u32).max(1);
    let th = ((h as f32 * scale).round() as u32).max(1);
    image::imageops::resize(image, tw, th, image::imageops::FilterType::Triangle)
}

pub(crate) fn make_library_thumbnail(blob: &Blob, max_edge: u32) -> RgbaImage {
    let screen = blob.screen();
    shrink_rgba(&screen, max_edge)
}

pub(crate) fn decode_display_proxy(source: &ImageSource) -> Result<Arc<RgbaImage>, String> {
    let bytes = match source {
        ImageSource::Memory(bytes) => Arc::clone(bytes),
        ImageSource::Disk(path) => crate::disk::read(path)
            .map(Arc::from)
            .map_err(|error| format!("Could not read {}: {error}", path.display()))?,
    };
    let raster = raster_from_bytes(&bytes)
        .map_err(|error| format!("Could not decode the photo: {error}"))?;
    let profile = crate::color::embedded_profile(&bytes);
    Ok(Arc::new(crate::color::for_display(
        raster.proxy,
        profile.as_deref(),
    )))
}

fn display_proxy_and_thumb(
    proxy: RgbaImage,
    profile: Option<&[u8]>,
) -> (Arc<RgbaImage>, Arc<RgbaImage>) {
    let display = Arc::new(crate::color::for_display(proxy, profile));
    let thumb = if display.width().max(display.height()) <= COVER_THUMB_EDGE {
        Arc::clone(&display)
    } else {
        Arc::new(shrink_rgba(&display, COVER_THUMB_EDGE))
    };
    (display, thumb)
}

fn decode_blob(path: &Path, bytes: Vec<u8>, store_on_disk: bool) -> Result<Blob, String> {
    let raster = raster_from_bytes(&bytes)
        .map_err(|error| format!("Could not decode {}: {error}", path.display()))?;
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("photo")
        .to_string();
    let profile = crate::color::embedded_profile(&bytes);
    let (display, thumb) = display_proxy_and_thumb(raster.proxy, profile.as_deref());
    let store = if store_on_disk {
        BlobBytes::OnDisk(path.to_path_buf())
    } else {
        BlobBytes::InMemory(Arc::from(bytes))
    };
    Ok(Blob {
        name,
        ext: image_ext(path),
        width: raster.width.max(1),
        height: raster.height.max(1),
        bytes: store,
        proxy: Some(display),
        thumb,
        source: None,
        uid: next_blob_uid(),
    })
}

pub(crate) fn blob_from_bytes(name: &str, bytes: Vec<u8>) -> Result<Blob, String> {
    let format = image::guess_format(&bytes)
        .map_err(|_error| "Photo must be a png, jpeg, or webp".to_string())?;
    let ext = match format {
        image::ImageFormat::Png => "png",
        image::ImageFormat::Jpeg => "jpg",
        image::ImageFormat::WebP => "webp",
        _ => return Err("Photo must be a png, jpeg, or webp".to_string()),
    };
    let raster = raster_from_bytes(&bytes)
        .map_err(|error| format!("Could not decode the photo: {error}"))?;
    let profile = crate::color::embedded_profile(&bytes);
    let (display, thumb) = display_proxy_and_thumb(raster.proxy, profile.as_deref());
    Ok(Blob {
        name: name.to_string(),
        ext: ext.to_string(),
        width: raster.width.max(1),
        height: raster.height.max(1),
        bytes: BlobBytes::InMemory(Arc::from(bytes)),
        proxy: Some(display),
        thumb,
        source: None,
        uid: next_blob_uid(),
    })
}

pub(in crate::library) fn placeholder_blob(ext: &str) -> Blob {
    let blank = Arc::new(RgbaImage::from_pixel(1, 1, image::Rgba([0, 0, 0, 0])));
    Blob {
        name: String::new(),
        ext: ext.to_string(),
        width: 1,
        height: 1,
        bytes: BlobBytes::InMemory(Arc::from([])),
        proxy: Some(Arc::clone(&blank)),
        thumb: blank,
        source: None,
        uid: next_blob_uid(),
    }
}

fn image_ext(path: &Path) -> String {
    match path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("webp") => "webp".to_string(),
        Some("jpg" | "jpeg") => "jpg".to_string(),
        _ => "png".to_string(),
    }
}
