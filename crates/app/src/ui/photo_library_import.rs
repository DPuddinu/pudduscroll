use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};

use eframe::egui;
use image::RgbaImage;

use super::{IncomingPhoto, PudduScrollApp, Route};
use crate::host::PickedFile;
use crate::library::{Blob, LibraryPhoto, NewLibraryPhoto, make_library_thumbnail};

static IMPORT_SEQ: AtomicU64 = AtomicU64::new(0);

const SUPPORTED_EXTS: &[&str] = &["jpg", "jpeg", "webp", "png"];

pub(super) struct LibraryImportState {
    pub(super) job_id: u64,
    pub(super) total: usize,
    pub(super) done: usize,
    pub(super) skipped: usize,
    pub(super) cancel: Arc<AtomicBool>,
    pub(super) rx: Receiver<LibraryImportMsg>,
}

pub(super) enum LibraryImportMsg {
    Total {
        job_id: u64,
        total: usize,
    },
    Item {
        job_id: u64,
        carousel_id: u64,
        photo: NewLibraryPhoto,
        staged: PathBuf,
        thumb: RgbaImage,
    },
    Failed {
        job_id: u64,
    },
    Done {
        job_id: u64,
    },
}

struct ImportJob {
    job_id: u64,
    carousel_id: u64,
    max_edge: u32,
    cancel: Arc<AtomicBool>,
    tx: mpsc::Sender<LibraryImportMsg>,
    repaint: egui::Context,
}

#[cfg(not(target_arch = "wasm32"))]
fn is_supported_image(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase)
        .is_some_and(|ext| SUPPORTED_EXTS.contains(&ext.as_str()))
}

#[cfg(not(target_arch = "wasm32"))]
fn collect_folder_images(dir: &Path, out: &mut Vec<PathBuf>) {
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

fn thumbnail_max_edge(ctx: &egui::Context, thumb_size: f32) -> u32 {
    let ppp = ctx.pixels_per_point().max(1.0);
    ((thumb_size * ppp).round() as u32).clamp(256, 1024)
}

impl PudduScrollApp {
    pub(super) fn poll_library_import(&mut self, ctx: &egui::Context) {
        let Some(mut state) = self.library_import.take() else {
            return;
        };
        let mut finished = false;
        while let Ok(msg) = state.rx.try_recv() {
            match msg {
                LibraryImportMsg::Total { job_id, total } if job_id == state.job_id => {
                    state.total = total;
                }
                LibraryImportMsg::Item {
                    job_id,
                    carousel_id,
                    photo,
                    staged,
                    thumb,
                } if job_id == state.job_id => {
                    state.done += 1;
                    self.insert_imported_photo(ctx, carousel_id, photo, &staged, &thumb);
                }
                LibraryImportMsg::Failed { job_id } if job_id == state.job_id => {
                    state.done += 1;
                    state.skipped += 1;
                }
                LibraryImportMsg::Done { job_id } if job_id == state.job_id => {
                    finished = true;
                }
                _ => {}
            }
        }
        if finished {
            if state.skipped > 0 {
                self.toast(format!("Skipped {} unreadable file(s)", state.skipped));
            }
            self.status = if state.cancel.load(Ordering::Relaxed) {
                "Import cancelled".to_string()
            } else {
                "Import finished".to_string()
            };
        } else {
            ctx.request_repaint();
            self.library_import = Some(state);
        }
    }

    fn insert_imported_photo(
        &mut self,
        ctx: &egui::Context,
        carousel_id: u64,
        photo: NewLibraryPhoto,
        staged: &Path,
        thumb: &RgbaImage,
    ) {
        let photo_id = match self.library.add_library_photo(carousel_id, photo, staged) {
            Ok(photo_id) => photo_id,
            Err(error) => {
                let _ = crate::disk::remove_file(staged);
                self.toast(error);
                return;
            }
        };
        let color = egui::ColorImage::from_rgba_unmultiplied(
            [thumb.width() as usize, thumb.height() as usize],
            thumb.as_raw(),
        );
        let texture = ctx.load_texture(
            format!("lib-{carousel_id}-{photo_id}"),
            color,
            egui::TextureOptions::LINEAR,
        );
        self.library_thumb_pending.remove(&(carousel_id, photo_id));
        self.library_textures
            .insert((carousel_id, photo_id), texture);
    }

    fn begin_library_import(&mut self, ctx: &egui::Context, carousel_id: u64) -> ImportJob {
        let job_id = self.next_token();
        let cancel = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        self.library_import = Some(LibraryImportState {
            job_id,
            total: 0,
            done: 0,
            skipped: 0,
            cancel: Arc::clone(&cancel),
            rx,
        });
        ImportJob {
            job_id,
            carousel_id,
            max_edge: thumbnail_max_edge(ctx, self.settings.library_thumb_size),
            cancel,
            tx,
            repaint: ctx.clone(),
        }
    }

    pub(super) fn start_library_import_files(&mut self, ctx: &egui::Context) {
        let Route::Carousel(carousel_id) = self.route else {
            return;
        };
        let existing_sources = self.existing_library_sources(carousel_id);
        let job = self.begin_library_import(ctx, carousel_id);
        crate::host::pick_images("Import photos", "Images", SUPPORTED_EXTS, move |picked| {
            if picked.is_empty() {
                let _ = job.tx.send(LibraryImportMsg::Done { job_id: job.job_id });
                job.repaint.request_repaint();
                return;
            }
            crate::host::spawn(move || import_picked_files(&job, picked, existing_sources));
        });
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn start_library_import_folder(&mut self, ctx: &egui::Context) {
        let Route::Carousel(carousel_id) = self.route else {
            return;
        };
        let existing_sources = self.existing_library_sources(carousel_id);
        let job = self.begin_library_import(ctx, carousel_id);
        crate::host::pick_folder("Import folder", move |folder| {
            let Some(folder) = folder else {
                let _ = job.tx.send(LibraryImportMsg::Done { job_id: job.job_id });
                job.repaint.request_repaint();
                return;
            };
            crate::host::spawn(move || {
                let mut paths = Vec::new();
                collect_folder_images(&folder, &mut paths);
                let picked: Vec<PickedFile> = paths.into_iter().map(PickedFile::Path).collect();
                import_picked_files(&job, picked, existing_sources);
            });
        });
    }

    fn existing_library_sources(&self, carousel_id: u64) -> HashSet<String> {
        self.library
            .carousels
            .iter()
            .find(|carousel| carousel.id == carousel_id)
            .map(|carousel| {
                carousel
                    .library_photos
                    .iter()
                    .filter_map(|item| item.source.clone())
                    .collect()
            })
            .unwrap_or_default()
    }

    pub(super) fn request_library_texture(
        &mut self,
        ctx: &egui::Context,
        carousel_id: u64,
        item: &LibraryPhoto,
    ) -> Option<egui::TextureId> {
        let key = (carousel_id, item.id);
        if let Some(handle) = self.library_textures.get(&key) {
            return Some(handle.id());
        }
        if self.library_thumb_pending.insert(key) {
            let photo = item.clone();
            let photo_id = item.id;
            let max_edge = thumbnail_max_edge(ctx, self.settings.library_thumb_size);
            let tx = self.photo_tx.clone();
            let repaint = ctx.clone();
            crate::host::spawn(move || {
                let image = crate::library::load_library_photo(carousel_id, &photo)
                    .map(|blob| make_library_thumbnail(&blob, max_edge));
                let _ = tx.send(IncomingPhoto::LibraryThumb {
                    carousel_id,
                    photo_id,
                    image,
                });
                repaint.request_repaint();
            });
            ctx.request_repaint();
        }
        None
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

fn import_picked_files(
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
