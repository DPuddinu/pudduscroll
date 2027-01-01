mod archive;
mod input;

use std::collections::HashMap;
use std::io::Cursor;
use std::path::Path;

use image::RgbaImage;
use pudduscroll_core::{FrameId, Layout};

pub(crate) use archive::{carousel_package, read_carousel_package};
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use input::download_image;
#[cfg(any(test, target_arch = "wasm32"))]
pub(crate) use input::pasted_image;
pub(crate) use input::{
    clipboard_has_image, clipboard_image, clipboard_image_stamp, direct_image_url, linked_image,
};

use super::{
    Blob, Carousel, DiskScope, PhotoDisk, blob_from_bytes, library_directory, load_blob,
    load_blob_in_memory, placeholder_blob,
};

fn load_scope_photos(
    root: &Path,
    scope: DiskScope,
    layout: &Layout,
    disk: &HashMap<FrameId, PhotoDisk>,
    photos: &mut HashMap<FrameId, Blob>,
) -> Result<(), String> {
    let pending: Vec<(FrameId, PhotoDisk, String)> = disk
        .iter()
        .filter(|(frame_id, _)| !photos.contains_key(frame_id))
        .map(|(frame_id, meta)| {
            let name = layout
                .frame(*frame_id)
                .and_then(|frame| frame.photo.as_ref())
                .map_or_else(
                    || format!("photo-{}", frame_id.0),
                    |photo| photo.name.clone(),
                );
            (*frame_id, meta.clone(), name)
        })
        .collect();
    for (frame_id, meta, name) in pending {
        let path = root
            .join("images")
            .join(scope.photo_file(frame_id, &meta.ext));
        let mut blob = load_blob_in_memory(&path)?;
        blob.name = name;
        blob.source.clone_from(&meta.source);
        photos.insert(frame_id, blob);
    }
    Ok(())
}

fn detach_carousel_from_disk(carousel: &mut Carousel) -> Result<(), String> {
    if let Some(cover) = &mut carousel.cover {
        cover.detach_from_disk()?;
    }
    for blob in carousel.photos.values_mut() {
        blob.detach_from_disk()?;
    }
    for snapshot in &mut carousel.snapshots {
        if let Some(cover) = &mut snapshot.cover {
            cover.detach_from_disk()?;
        }
        for blob in snapshot.photos.values_mut() {
            blob.detach_from_disk()?;
        }
    }
    Ok(())
}

pub(crate) fn load_carousel_photos(carousel: &mut Carousel, root: &Path) -> Result<(), String> {
    load_scope_photos(
        root,
        DiskScope::carousel(carousel.id),
        &carousel.layout,
        &carousel.disk,
        &mut carousel.photos,
    )?;
    let carousel_id = carousel.id;
    for snapshot in &mut carousel.snapshots {
        load_scope_photos(
            root,
            DiskScope::snapshot(carousel_id, snapshot.id),
            &snapshot.layout,
            &snapshot.disk,
            &mut snapshot.photos,
        )?;
    }
    Ok(())
}

pub(crate) fn load_frame_photo(
    carousel_id: u64,
    frame_id: FrameId,
    meta: &PhotoDisk,
    name: &str,
) -> Result<Blob, String> {
    let path = library_directory()
        .join("images")
        .join(meta.file_name(DiskScope::carousel(carousel_id), frame_id));
    let mut blob = load_blob(&path)?;
    blob.name = name.to_string();
    blob.source.clone_from(&meta.source);
    Ok(blob)
}

pub(crate) fn blob_from_cover_image(image: &RgbaImage) -> Result<Blob, String> {
    let mut bytes = Vec::new();
    image::DynamicImage::ImageRgba8(image.clone())
        .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
        .map_err(|error| format!("Could not save the cover: {error}"))?;
    blob_from_bytes("cover.png", bytes)
}

pub(crate) fn blank_template_cover() -> Blob {
    let image = RgbaImage::from_pixel(8, 6, image::Rgba([36, 36, 36, 255]));
    blob_from_cover_image(&image).unwrap_or_else(|_| placeholder_blob("png"))
}
