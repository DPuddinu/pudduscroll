use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use image::RgbaImage;
use pudduscroll_core::{FrameId, raster_from_bytes};

use super::{
    Blob, BlobBytes, COVER_THUMB_EDGE, DiskScope, ImageSource, Library, LibraryPhoto,
    LibrarySnapshot, PhotoDisk, SnapshotImage, Template, next_blob_uid,
};

pub fn write_snapshot(root: &Path, snapshot: &LibrarySnapshot) -> Result<(), String> {
    crate::disk::create_dir_all(root.join("images")).map_err(|error| error.to_string())?;
    if let Some(images) = &snapshot.images {
        write_named_images(root, images, &snapshot.keep)?;
    }
    let destination = root.join("library.txt");
    let temporary = root.join("library.txt.tmp");
    crate::disk::write(&temporary, &snapshot.text).map_err(|error| error.to_string())?;
    let _ = crate::disk::remove_file(&destination);
    crate::disk::rename(&temporary, &destination).map_err(|error| error.to_string())?;
    crate::disk::sync();
    Ok(())
}

#[must_use]
pub fn library_directory() -> PathBuf {
    #[cfg(target_arch = "wasm32")]
    {
        return PathBuf::from("pudduscroll");
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        if let Some(dir) = std::env::var_os("LOCALAPPDATA") {
            return PathBuf::from(dir).join("pudduscroll");
        }
        if let Some(dir) = std::env::var_os("XDG_DATA_HOME") {
            return PathBuf::from(dir).join("pudduscroll");
        }
        if let Some(home) = std::env::var_os("HOME") {
            let home = PathBuf::from(home);
            if cfg!(target_os = "macos") {
                return home
                    .join("Library")
                    .join("Application Support")
                    .join("pudduscroll");
            }
            return home.join(".local").join("share").join("pudduscroll");
        }
        PathBuf::from("pudduscroll")
    }
}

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

pub(crate) fn import_staging_path(job_id: u64, seq: u64, ext: &str) -> PathBuf {
    library_directory()
        .join("imports")
        .join(format!("{job_id}-{seq}.{ext}"))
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

pub(super) fn placeholder_blob(ext: &str) -> Blob {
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

pub(super) fn template_cover_file(template_id: u64, ext: &str) -> String {
    format!("t{template_id}.{ext}")
}

fn cover_file(template: &Template) -> String {
    template_cover_file(template.id, &template.cover.ext)
}

fn collect_scope_names(
    names: &mut HashSet<String>,
    scope: DiskScope,
    disk: &HashMap<FrameId, PhotoDisk>,
    cover: Option<&Blob>,
) {
    if let Some(cover) = cover {
        names.insert(scope.cover_file(&cover.ext));
    }
    for (frame_id, meta) in disk {
        names.insert(meta.file_name(scope, *frame_id));
    }
}

fn collect_scope_files(
    files: &mut Vec<SnapshotImage>,
    scope: DiskScope,
    disk: &HashMap<FrameId, PhotoDisk>,
    photos: &HashMap<FrameId, Blob>,
    cover: Option<&Blob>,
) {
    if let Some(cover) = cover {
        files.push(SnapshotImage {
            name: scope.cover_file(&cover.ext),
            source: cover.image_source(),
        });
    }
    for (frame_id, blob) in photos {
        let name = disk.get(frame_id).map_or_else(
            || scope.photo_file(*frame_id, &blob.ext),
            |meta| meta.file_name(scope, *frame_id),
        );
        files.push(SnapshotImage {
            name,
            source: blob.image_source(),
        });
    }
}

pub(super) fn referenced_image_names(library: &Library) -> HashSet<String> {
    let mut names = HashSet::new();
    for template in &library.templates {
        names.insert(cover_file(template));
    }
    for carousel in &library.carousels {
        collect_scope_names(
            &mut names,
            DiskScope::carousel(carousel.id),
            &carousel.disk,
            carousel.cover.as_ref(),
        );
        for item in &carousel.library_photos {
            names.insert(DiskScope::carousel(carousel.id).library_file(item.id, &item.ext));
        }
        for snapshot in &carousel.snapshots {
            collect_scope_names(
                &mut names,
                DiskScope::snapshot(carousel.id, snapshot.id),
                &snapshot.disk,
                snapshot.cover.as_ref(),
            );
        }
    }
    names
}

pub(super) fn image_files(library: &Library) -> Vec<SnapshotImage> {
    let mut files = Vec::new();
    for template in &library.templates {
        files.push(SnapshotImage {
            name: cover_file(template),
            source: template.cover.image_source(),
        });
    }
    for carousel in &library.carousels {
        collect_scope_files(
            &mut files,
            DiskScope::carousel(carousel.id),
            &carousel.disk,
            &carousel.photos,
            carousel.cover.as_ref(),
        );
        for snapshot in &carousel.snapshots {
            collect_scope_files(
                &mut files,
                DiskScope::snapshot(carousel.id, snapshot.id),
                &snapshot.disk,
                &snapshot.photos,
                snapshot.cover.as_ref(),
            );
        }
    }
    files
}

fn write_named_images(
    root: &Path,
    files: &[SnapshotImage],
    keep: &HashSet<String>,
) -> Result<(), String> {
    let dir = root.join("images");
    crate::disk::create_dir_all(&dir).map_err(|error| error.to_string())?;
    for image in files {
        let destination = dir.join(&image.name);
        match &image.source {
            ImageSource::Memory(bytes) => {
                crate::disk::write(&destination, bytes.as_ref())
                    .map_err(|error| error.to_string())?;
            }
            ImageSource::Disk(path) => {
                if path != &destination || !crate::disk::exists(&destination) {
                    let bytes = crate::disk::read(path)
                        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
                    crate::disk::write(&destination, bytes).map_err(|error| error.to_string())?;
                }
            }
        }
    }
    if let Ok(entries) = crate::disk::list(&dir) {
        for path in entries {
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            if !keep.contains(&name) {
                let _ = crate::disk::remove_file(&path);
            }
        }
    }
    Ok(())
}

fn copy_file_if_present(from: &Path, to: &Path) {
    if crate::disk::exists(from)
        && let Ok(bytes) = crate::disk::read(from)
    {
        let _ = crate::disk::write(to, bytes);
    }
}

pub(super) fn copy_scope_files(
    from: DiskScope,
    to: DiskScope,
    disk: &HashMap<FrameId, PhotoDisk>,
    cover: Option<&Blob>,
) {
    let dir = library_directory().join("images");
    for (frame_id, meta) in disk {
        copy_file_if_present(
            &dir.join(meta.file_name(from, *frame_id)),
            &dir.join(to.photo_file(*frame_id, &meta.ext)),
        );
    }
    if let Some(cover) = cover {
        copy_file_if_present(
            &dir.join(from.cover_file(&cover.ext)),
            &dir.join(to.cover_file(&cover.ext)),
        );
    }
}
