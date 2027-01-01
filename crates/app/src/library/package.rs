use std::collections::{HashMap, HashSet};
use std::io::{Cursor, Read, Write as IoWrite};
use std::path::Path;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Duration;

use image::RgbaImage;
use pudduscroll_core::{FrameId, Layout};

use super::codec::{package_text, parse_library, split_word};
use super::{
    Blob, BlobBytes, Carousel, DiskScope, MAX_LINK_BYTES, PhotoDisk, blob_from_bytes,
    library_directory, load_blob, load_blob_in_memory, placeholder_blob,
};

const MAX_PASTE_BYTES: usize = 128 * 1024 * 1024;
const MAX_PACKAGE_TEXT: u64 = 2 * 1024 * 1024;
#[cfg(not(target_arch = "wasm32"))]
const LINK_TIMEOUT: Duration = Duration::from_secs(20);

pub(crate) fn direct_image_url(url: &str) -> Result<(), String> {
    let url = url.trim();
    let Some((scheme, rest)) = url.split_once("://") else {
        return Err("Enter an http or https image link".to_string());
    };
    if !matches!(scheme.to_ascii_lowercase().as_str(), "http" | "https") {
        return Err("Enter an http or https image link".to_string());
    }
    if rest.is_empty()
        || rest
            .chars()
            .any(|ch| ch.is_whitespace() || ch.is_control() || ch == '\\')
    {
        return Err("Enter an http or https image link".to_string());
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    if host.is_empty() || host.starts_with(':') {
        return Err("Enter an http or https image link".to_string());
    }
    Ok(())
}

pub(crate) fn linked_image(url: &str, bytes: Vec<u8>) -> Result<Blob, String> {
    direct_image_url(url)?;
    let mut blob = blob_from_bytes(&link_name(url), bytes)?;
    blob.source = Some(url.trim().to_string());
    Ok(blob)
}

fn write_zip_file(
    writer: &mut zip::ZipWriter<Cursor<Vec<u8>>>,
    options: zip::write::SimpleFileOptions,
    path: &str,
    bytes: &[u8],
) -> Result<(), String> {
    writer
        .start_file(path, options)
        .map_err(|error| format!("Could not share the carousel: {error}"))?;
    writer.write_all(bytes).map_err(|error| error.to_string())
}

fn write_blob_zip(
    writer: &mut zip::ZipWriter<Cursor<Vec<u8>>>,
    options: zip::write::SimpleFileOptions,
    path: &str,
    blob: &Blob,
) -> Result<(), String> {
    match &blob.bytes {
        BlobBytes::InMemory(bytes) => write_zip_file(writer, options, path, bytes.as_ref()),
        BlobBytes::OnDisk(source) => {
            let bytes = crate::disk::read(source)
                .map_err(|error| format!("Could not share the carousel: {error}"))?;
            write_zip_file(writer, options, path, &bytes)
        }
    }
}

fn write_scope_package_images(
    writer: &mut zip::ZipWriter<Cursor<Vec<u8>>>,
    options: zip::write::SimpleFileOptions,
    images: &Path,
    scope: DiskScope,
    disk: &HashMap<FrameId, PhotoDisk>,
    photos: &HashMap<FrameId, Blob>,
    cover: Option<&Blob>,
) -> Result<(), String> {
    for (frame_id, meta) in disk {
        let zip_name = scope.photo_file(*frame_id, &meta.ext);
        let path = format!("images/{zip_name}");
        if let Some(blob) = photos.get(frame_id) {
            write_blob_zip(writer, options, &path, blob)?;
        } else {
            let disk_name = meta.file_name(scope, *frame_id);
            let bytes = crate::disk::read(images.join(&disk_name))
                .map_err(|error| format!("Could not share the carousel: {error}"))?;
            write_zip_file(writer, options, &path, &bytes)?;
        }
    }
    if let Some(cover) = cover {
        let name = scope.cover_file(&cover.ext);
        write_blob_zip(writer, options, &format!("images/{name}"), cover)?;
    }
    Ok(())
}

pub(crate) fn carousel_package(carousel: &Carousel) -> Result<Vec<u8>, String> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    write_zip_file(
        &mut writer,
        options,
        "library.txt",
        package_text(carousel).as_bytes(),
    )?;
    let images = library_directory().join("images");
    write_scope_package_images(
        &mut writer,
        options,
        &images,
        DiskScope::carousel(carousel.id),
        &carousel.disk,
        &carousel.photos,
        carousel.cover.as_ref(),
    )?;
    for snapshot in &carousel.snapshots {
        write_scope_package_images(
            &mut writer,
            options,
            &images,
            DiskScope::snapshot(carousel.id, snapshot.id),
            &snapshot.disk,
            &snapshot.photos,
            snapshot.cover.as_ref(),
        )?;
    }
    writer
        .finish()
        .map_err(|error| format!("Could not share the carousel: {error}"))
        .map(Cursor::into_inner)
}

pub(crate) fn read_carousel_package(bytes: &[u8]) -> Result<Carousel, String> {
    let package = read_package(bytes)?;
    let root = std::env::temp_dir().join(format!(
        "pudduscroll-package-{}-{}",
        std::process::id(),
        web_time::SystemTime::now()
            .duration_since(web_time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos())
    ));
    let outcome = (|| {
        crate::disk::create_dir_all(root.join("images")).map_err(|error| error.to_string())?;
        crate::disk::write(root.join("library.txt"), &package.text)
            .map_err(|error| error.to_string())?;
        for (name, bytes) in &package.images {
            crate::disk::write(root.join("images").join(name), bytes)
                .map_err(|error| error.to_string())?;
        }
        let library = parse_library(&package.text, &root)?;
        if !library.templates.is_empty() || library.carousels.len() != 1 {
            return Err("A share file holds one carousel".to_string());
        }
        let mut carousel = library
            .carousels
            .into_iter()
            .next()
            .ok_or_else(|| "A share file holds one carousel".to_string())?;
        load_carousel_photos(&mut carousel, &root)?;
        detach_carousel_from_disk(&mut carousel)?;
        let expected = photo_names(&carousel);
        let stored = package
            .images
            .iter()
            .map(|(name, _)| name.clone())
            .filter(|name| !name.contains("-cover."))
            .collect::<HashSet<_>>();
        if expected != stored {
            return Err("Share file photos do not match the carousel".to_string());
        }
        Ok(carousel)
    })();
    let _ = crate::disk::remove_dir_all(&root);
    outcome
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn download_image(url: &str) -> Result<Vec<u8>, String> {
    direct_image_url(url)?;
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(LINK_TIMEOUT)
        .timeout(LINK_TIMEOUT)
        .build();
    let response = agent
        .get(url.trim())
        .call()
        .map_err(|error| format!("Could not download the photo: {error}"))?;
    if direct_image_url(response.get_url()).is_err() {
        return Err("Could not download the photo".to_string());
    }
    if let Some(length) = response
        .header("Content-Length")
        .and_then(|value| value.parse::<u64>().ok())
        && length > MAX_LINK_BYTES
    {
        return Err("Photo is larger than 32 MB".to_string());
    }
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(MAX_LINK_BYTES.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|error| format!("Could not download the photo: {error}"))?;
    if bytes.len() as u64 > MAX_LINK_BYTES {
        return Err("Photo is larger than 32 MB".to_string());
    }
    Ok(bytes)
}

pub(crate) fn pasted_image(width: usize, height: usize, rgba: &[u8]) -> Result<Blob, String> {
    let width = u32::try_from(width).map_err(|_error| "Clipboard has no image".to_string())?;
    let height = u32::try_from(height).map_err(|_error| "Clipboard has no image".to_string())?;
    if width == 0 || height == 0 {
        return Err("Clipboard has no image".to_string());
    }
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or_else(|| "Photo is too large".to_string())?;
    if expected > MAX_PASTE_BYTES {
        return Err("Photo is too large".to_string());
    }
    if rgba.len() != expected {
        return Err("Clipboard has no image".to_string());
    }
    let image = image::RgbaImage::from_raw(width, height, rgba.to_vec())
        .ok_or_else(|| "Clipboard has no image".to_string())?;
    let mut bytes = Vec::new();
    image::DynamicImage::ImageRgba8(image)
        .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
        .map_err(|error| format!("Could not read the clipboard: {error}"))?;
    blob_from_bytes("Pasted.png", bytes)
}

pub(crate) fn clipboard_image() -> Result<Blob, String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut clipboard = arboard::Clipboard::new()
            .map_err(|error| format!("Could not read the clipboard: {error}"))?;
        let image = clipboard
            .get_image()
            .map_err(|_error| "Clipboard has no image".to_string())?;
        pasted_image(image.width, image.height, image.bytes.as_ref())
    }
    #[cfg(target_arch = "wasm32")]
    {
        Err("Copy an image first".to_string())
    }
}

pub(crate) fn clipboard_image_stamp() -> Option<u64> {
    #[cfg(windows)]
    {
        windows_clipboard_stamp()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

pub(crate) fn clipboard_has_image() -> bool {
    #[cfg(windows)]
    {
        clipboard_image_stamp().is_some()
    }
    #[cfg(all(not(windows), not(target_arch = "wasm32")))]
    {
        arboard::Clipboard::new()
            .ok()
            .and_then(|mut clipboard| clipboard.get_image().ok())
            .is_some()
    }
    #[cfg(target_arch = "wasm32")]
    {
        false
    }
}

#[cfg(windows)]
fn windows_clipboard_stamp() -> Option<u64> {
    let seq = clipboard_win::raw::seq_num()?;
    let png = clipboard_win::raw::register_format("PNG")
        .is_some_and(|format| clipboard_win::raw::is_format_avail(format.get()));
    let bitmap = clipboard_win::raw::is_format_avail(clipboard_win::formats::CF_DIB)
        || clipboard_win::raw::is_format_avail(clipboard_win::formats::CF_DIBV5)
        || clipboard_win::raw::is_format_avail(clipboard_win::formats::CF_BITMAP);
    (png || bitmap).then_some(u64::from(seq.get()))
}

fn link_name(url: &str) -> String {
    let path = url.trim().split(['?', '#']).next().unwrap_or("");
    let segment = path.rsplit('/').next().unwrap_or("").trim();
    let name: String = segment
        .chars()
        .filter(|ch| !ch.is_control() && *ch != '\\' && *ch != '"')
        .take(80)
        .collect();
    if name.is_empty() {
        "photo".to_string()
    } else {
        name
    }
}

struct PackageFiles {
    text: String,
    images: Vec<(String, Vec<u8>)>,
}

fn read_package(bytes: &[u8]) -> Result<PackageFiles, String> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes))
        .map_err(|error| format!("Could not read the share file: {error}"))?;
    let mut text = None;
    let mut images = Vec::new();
    for index in 0..archive.len() {
        let mut file = archive
            .by_index(index)
            .map_err(|error| format!("Could not read the share file: {error}"))?;
        let raw = file.name().replace('\\', "/");
        if raw.split('/').any(|part| part == "..") || raw.starts_with('/') || raw.contains(':') {
            return Err("Share file has a path outside the carousel".to_string());
        }
        if file.is_dir() {
            if raw.trim_end_matches('/') == "images" {
                continue;
            }
            return Err("Share file has an unexpected file".to_string());
        }
        match package_entry(&raw)? {
            PackageKind::Text => {
                if text.is_some() {
                    return Err("A share file holds one carousel".to_string());
                }
                let bytes = read_capped(&mut file, MAX_PACKAGE_TEXT)?;
                text = Some(
                    String::from_utf8(bytes)
                        .map_err(|_error| "Share file text is not readable".to_string())?,
                );
            }
            PackageKind::Image(name) => {
                if images.iter().any(|(have, _)| have == &name) {
                    return Err("Share file has an unexpected file".to_string());
                }
                images.push((name, read_capped(&mut file, MAX_LINK_BYTES)?));
            }
        }
    }
    let text = text.ok_or_else(|| "A share file holds one carousel".to_string())?;
    package_shape(&text)?;
    Ok(PackageFiles { text, images })
}

enum PackageKind {
    Text,
    Image(String),
}

fn package_entry(name: &str) -> Result<PackageKind, String> {
    let parts: Vec<&str> = name.split('/').filter(|part| !part.is_empty()).collect();
    match parts.as_slice() {
        ["library.txt"] => Ok(PackageKind::Text),
        ["images", file] if image_file_name(file) => Ok(PackageKind::Image((*file).to_string())),
        _ => Err("Share file has an unexpected file".to_string()),
    }
}

fn image_file_name(name: &str) -> bool {
    let Some((stem, ext)) = name.rsplit_once('.') else {
        return false;
    };
    if !matches!(ext, "png" | "jpg" | "webp") {
        return false;
    }
    let Some(rest) = stem.strip_prefix('c') else {
        return false;
    };
    let digits = |text: &str| !text.is_empty() && text.chars().all(|ch| ch.is_ascii_digit());
    if let Some((carousel, frame)) = rest.split_once("-f") {
        return digits(carousel) && digits(frame);
    }
    if let Some((carousel, cover)) = rest.split_once("-cover") {
        return cover.is_empty() && digits(carousel);
    }
    if let Some((carousel, after)) = rest.split_once("-s") {
        if !digits(carousel) {
            return false;
        }
        if let Some((snapshot, frame)) = after.split_once("-f") {
            return digits(snapshot) && digits(frame);
        }
        if let Some((snapshot, cover)) = after.split_once("-cover") {
            return cover.is_empty() && digits(snapshot);
        }
    }
    false
}

fn package_shape(text: &str) -> Result<(), String> {
    let mut header = false;
    let mut templates = 0;
    let mut carousels = 0;
    for line in text.lines() {
        let (word, rest) = split_word(line.trim());
        match word {
            "pudduscroll" if rest == "1" => header = true,
            "template" => templates += 1,
            "carousel" => carousels += 1,
            _ => {}
        }
    }
    if header && templates == 0 && carousels == 1 {
        Ok(())
    } else {
        Err("A share file holds one carousel".to_string())
    }
}

fn photo_names(carousel: &Carousel) -> HashSet<String> {
    let carousel_scope = DiskScope::carousel(carousel.id);
    let mut names: HashSet<String> = carousel
        .disk
        .iter()
        .map(|(frame_id, meta)| carousel_scope.photo_file(*frame_id, &meta.ext))
        .collect();
    for snapshot in &carousel.snapshots {
        let scope = DiskScope::snapshot(carousel.id, snapshot.id);
        for (frame_id, meta) in &snapshot.disk {
            names.insert(scope.photo_file(*frame_id, &meta.ext));
        }
    }
    names
}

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

fn read_capped(reader: &mut impl Read, max: u64) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    reader
        .take(max.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > max {
        Err("Share file is too large".to_string())
    } else {
        Ok(bytes)
    }
}
