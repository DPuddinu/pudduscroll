use std::collections::HashSet;
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use image::RgbaImage;

#[cfg(not(target_arch = "wasm32"))]
use super::SUPPORTED_EXTS;
use super::{ImportJob, LibraryImportMsg};
use crate::host::PickedFile;
use crate::library::{Blob, NewLibraryPhoto, make_library_thumbnail};

static IMPORT_SEQ: AtomicU64 = AtomicU64::new(0);

#[cfg(not(target_arch = "wasm32"))]
fn is_supported_image(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase)
        .is_some_and(|ext| SUPPORTED_EXTS.contains(&ext.as_str()))
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn collect_folder_images(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            collect_folder_images(&path, out);
        } else if path.is_file() && is_supported_image(&path) {
            out.push(path);
        }
    }
}

fn dedup_picked_files(picked: Vec<PickedFile>, mut seen: HashSet<String>) -> Vec<PickedFile> {
    let mut queue = Vec::new();
    for item in picked {
        let key = match &item {
            PickedFile::Path(path) => path.to_string_lossy().to_string(),
            PickedFile::Bytes { name, bytes } => format!("bytes:{name}:{}", bytes.len()),
        };
        if seen.insert(key) {
            queue.push(item);
        }
    }
    queue
}

fn stage_imported_blob(
    job: &ImportJob,
    blob: &Blob,
) -> Result<(NewLibraryPhoto, PathBuf, RgbaImage), String> {
    let seq = IMPORT_SEQ.fetch_add(1, Ordering::Relaxed);
    let staged = crate::library::import_staging_path(job.job_id, seq, &blob.ext);
    if let Some(parent) = staged.parent() {
        crate::disk::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let bytes = blob.read_bytes()?;
    crate::disk::write(&staged, bytes.as_ref()).map_err(|error| error.to_string())?;
    let thumb = make_library_thumbnail(blob, job.max_edge);
    let photo = NewLibraryPhoto {
        name: blob.name.clone(),
        ext: blob.ext.clone(),
        width: blob.width,
        height: blob.height,
        source: blob.source.clone(),
    };
    Ok((photo, staged, thumb))
}

fn import_one_item(job: &ImportJob, item: &PickedFile) {
    let result = match item {
        PickedFile::Path(path) => crate::library::load_library_blob(path),
        PickedFile::Bytes { name, bytes } => crate::library::blob_from_bytes(name, bytes.clone()),
    };
    let msg = match result.and_then(|blob| stage_imported_blob(job, &blob)) {
        Ok((photo, staged, thumb)) => LibraryImportMsg::Item {
            job_id: job.job_id,
            carousel_id: job.carousel_id,
            photo,
            staged,
            thumb,
        },
        Err(_) => LibraryImportMsg::Failed { job_id: job.job_id },
    };
    let _ = job.tx.send(msg);
    job.repaint.request_repaint();
}

pub(super) fn import_picked_files(
    job: &ImportJob,
    picked: Vec<PickedFile>,
    existing_sources: HashSet<String>,
) {
    let queue = dedup_picked_files(picked, existing_sources);
    let total = queue.len();
    let _ = job.tx.send(LibraryImportMsg::Total {
        job_id: job.job_id,
        total,
    });
    job.repaint.request_repaint();

    if total > 0 {
        run_import_queue(job, &queue);
    }

    let _ = job.tx.send(LibraryImportMsg::Done { job_id: job.job_id });
    job.repaint.request_repaint();
}

#[cfg(not(target_arch = "wasm32"))]
fn run_import_queue(job: &ImportJob, queue: &[PickedFile]) {
    use std::sync::atomic::AtomicUsize;
    let next = AtomicUsize::new(0);
    let workers = std::thread::available_parallelism()
        .map_or(2, |count| count.get().clamp(1, 3))
        .min(queue.len());
    std::thread::scope(|scope| {
        for _ in 0..workers {
            let next = &next;
            scope.spawn(move || {
                while !job.cancel.load(Ordering::Relaxed) {
                    let idx = next.fetch_add(1, Ordering::Relaxed);
                    let Some(item) = queue.get(idx) else {
                        break;
                    };
                    import_one_item(job, item);
                }
            });
        }
    });
}

#[cfg(target_arch = "wasm32")]
fn run_import_queue(job: &ImportJob, queue: &[PickedFile]) {
    for item in queue {
        if job.cancel.load(Ordering::Relaxed) {
            break;
        }
        import_one_item(job, item);
    }
}
