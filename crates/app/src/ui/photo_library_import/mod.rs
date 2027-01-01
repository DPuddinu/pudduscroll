mod worker;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};

use eframe::egui;
use image::RgbaImage;

#[cfg(not(target_arch = "wasm32"))]
use crate::host::PickedFile;
use crate::library::{LibraryPhoto, NewLibraryPhoto, make_library_thumbnail};
use crate::ui::{IncomingPhoto, PudduScrollApp, Route};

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
            crate::host::spawn(move || worker::import_picked_files(&job, picked, existing_sources));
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
                worker::collect_folder_images(&folder, &mut paths);
                let picked: Vec<PickedFile> = paths.into_iter().map(PickedFile::Path).collect();
                worker::import_picked_files(&job, picked, existing_sources);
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
