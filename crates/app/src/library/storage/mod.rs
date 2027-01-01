mod decode;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use pudduscroll_core::FrameId;

pub use decode::load_blob;
pub(super) use decode::placeholder_blob;
pub(crate) use decode::{
    blob_from_bytes, decode_display_proxy, load_blob_in_memory, load_library_blob,
    load_library_photo, make_library_thumbnail,
};

use super::{
    Blob, DiskScope, ImageSource, Library, LibrarySnapshot, PhotoDisk, SnapshotImage, Template,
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

pub(crate) fn import_staging_path(job_id: u64, seq: u64, ext: &str) -> PathBuf {
    library_directory()
        .join("imports")
        .join(format!("{job_id}-{seq}.{ext}"))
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
