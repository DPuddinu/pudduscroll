use std::collections::{HashMap, HashSet};
use std::io::{Cursor, Read, Write as IoWrite};
use std::path::Path;

use pudduscroll_core::FrameId;

use super::{detach_carousel_from_disk, load_carousel_photos};
use crate::library::codec::{package_text, parse_library, split_word};
use crate::library::{
    Blob, BlobBytes, Carousel, DiskScope, MAX_LINK_BYTES, PhotoDisk, library_directory,
};

const MAX_PACKAGE_TEXT: u64 = 2 * 1024 * 1024;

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
