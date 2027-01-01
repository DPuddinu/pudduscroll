use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;

use eframe::egui;
#[cfg(not(target_arch = "wasm32"))]
use pudduscroll_core::existing_export_files;
use pudduscroll_core::{
    EncodedCanvas, ExportError, ExportFormat, ExportSettings, FrameId, FrameImages,
    canvas_file_name, export_layout_canvases_streaming, frame_intersects_canvas,
    layout_export_width, write_canvases,
};
use web_time::Instant;

use crate::host::PickedFile;
#[cfg(target_arch = "wasm32")]
use crate::library::pasted_image;
use crate::library::{
    BlobBytes, Carousel, ImageSource, carousel_package, clipboard_has_image, clipboard_image,
    clipboard_image_stamp, decode_display_proxy, direct_image_url, linked_image,
    read_carousel_package,
};

use super::draw::carousel_preview_image;
use super::{
    DecodeTarget, EstimateMsg, EstimateUpdate, ExportUpdate, IncomingPhoto, PudduScrollApp, Route,
};

impl PudduScrollApp {
    pub(super) fn schedule_estimate(&mut self) {
        self.estimate_after = Some(Instant::now() + Duration::from_millis(280));
        self.estimate_label.clear();
        self.estimate_done = 0;
    }

    pub(super) fn open_export(&mut self) {
        self.preview_index = 0;
        self.preview_texture = None;
        self.preview_key = None;
        self.preview_job = None;
        self.export_open = true;
        self.schedule_estimate();
    }

    pub(super) fn close_export_modal(&mut self) {
        self.export_open = false;
        self.estimate_canvases = None;
        self.estimate_rx = None;
        self.estimate_after = None;
        self.estimate_label.clear();
        self.preview_texture = None;
        self.preview_key = None;
        self.preview_job = None;
    }

    pub(super) fn preview_sources(&self, canvas: usize) -> HashMap<FrameId, PreviewSource> {
        let Route::Carousel(id) = self.route else {
            return HashMap::new();
        };
        let Some(carousel) = self
            .library
            .carousels
            .iter()
            .find(|carousel| carousel.id == id)
        else {
            return HashMap::new();
        };
        let ratio = carousel.layout.ratio.value();
        carousel
            .layout
            .frames
            .iter()
            .filter(|frame| frame_intersects_canvas(frame, canvas, ratio))
            .filter_map(|frame| {
                let blob = carousel.photos.get(&frame.id)?;
                let source = match blob.proxy() {
                    Some(proxy) => PreviewSource::Ready(proxy),
                    None => PreviewSource::Decode {
                        source: blob.image_source(),
                        fallback: blob.thumb(),
                    },
                };
                Some((frame.id, source))
            })
            .collect()
    }

    fn original_sources(&self) -> HashMap<FrameId, SourceBytes> {
        let Route::Carousel(id) = self.route else {
            return HashMap::new();
        };
        let Some(carousel) = self
            .library
            .carousels
            .iter()
            .find(|carousel| carousel.id == id)
        else {
            return HashMap::new();
        };
        carousel
            .photos
            .iter()
            .map(|(frame_id, blob)| {
                let source = match &blob.bytes {
                    BlobBytes::InMemory(bytes) => SourceBytes::Memory(Arc::clone(bytes)),
                    BlobBytes::OnDisk(path) => SourceBytes::Disk(path.clone()),
                };
                (*frame_id, source)
            })
            .collect()
    }

    pub(super) fn spawn_estimate(&mut self) {
        self.estimate_after = None;
        self.estimate_done = 0;
        self.estimate_label.clear();
        let Some(layout) = self.layout().cloned() else {
            return;
        };
        let encoded = self.original_sources();
        let quality = self.settings.quality;
        let format = self.settings.format;
        let geometry = self.geometry_revision;
        let (tx, rx) = mpsc::channel();
        let progress = tx.clone();
        crate::host::spawn(move || {
            let _ = progress.send(EstimateUpdate::Slide {
                done: 0,
                total: layout.canvas_count,
            });
            let result = export_layout_canvases_streaming(
                &layout,
                ExportSettings {
                    width: layout_export_width(&layout),
                    quality,
                    format,
                },
                |frame_id| match encoded.get(&frame_id) {
                    Some(source) => source.load().map(Some).map_err(ExportError::Encode),
                    None => Ok(None),
                },
                &|done, total| {
                    let _ = progress.send(EstimateUpdate::Slide { done, total });
                },
            )
            .map(Arc::from)
            .map_err(|error| error.to_string());
            let _ = tx.send(EstimateUpdate::Ready(EstimateMsg {
                geometry,
                quality,
                format,
                result,
            }));
        });
        self.estimate_rx = Some(rx);
    }

    pub(super) fn fill_frame(&mut self, ctx: &egui::Context, id: FrameId) {
        let Route::Carousel(carousel_id) = self.route else {
            return;
        };
        if self.loading.contains_key(&(carousel_id, id)) {
            return;
        }
        self.pick_image(
            ctx,
            "Add photo",
            DecodeTarget::Frame {
                carousel_id,
                frame_id: id,
            },
        );
    }

    pub(super) fn pick_image(
        &mut self,
        ctx: &egui::Context,
        title: &'static str,
        target: DecodeTarget,
    ) {
        let tx = self.photo_tx.clone();
        let ctx = ctx.clone();
        crate::host::pick_file(
            title,
            "Images",
            &["png", "jpg", "jpeg", "webp"],
            move |picked| {
                if let Some(picked) = picked {
                    let _ = tx.send(IncomingPhoto::Chosen { target, picked });
                }
                ctx.request_repaint();
            },
        );
    }

    pub(super) fn spawn_link(&mut self, ctx: &egui::Context, frame_id: FrameId, url: String) {
        let Route::Carousel(carousel_id) = self.route else {
            return;
        };
        if self.loading.contains_key(&(carousel_id, frame_id)) {
            return;
        }
        if let Err(error) = direct_image_url(&url) {
            self.toast(error);
            return;
        }
        let token = self.next_token();
        self.loading.insert((carousel_id, frame_id), token);
        self.status = "Loading photo…".to_string();
        self.link_open = false;
        let tx = self.photo_tx.clone();
        let ctx = ctx.clone();
        crate::host::fetch(url.clone(), move |bytes| {
            let result = bytes.and_then(|bytes| linked_image(&url, bytes));
            let _ = tx.send(IncomingPhoto::Decoded {
                token,
                target: DecodeTarget::Frame {
                    carousel_id,
                    frame_id,
                },
                result,
            });
            ctx.request_repaint();
        });
    }

    pub(super) fn share_carousel(&mut self) {
        let Route::Carousel(id) = self.route else {
            return;
        };
        if self.sharing {
            return;
        }
        let Some(carousel) = self
            .library
            .carousels
            .iter()
            .find(|carousel| carousel.id == id)
        else {
            return;
        };
        let packaged = Carousel {
            id: carousel.id,
            name: carousel.name.clone(),
            layout: carousel.layout.clone(),
            photos: carousel.photos.clone(),
            disk: carousel.disk.clone(),
            cover: carousel.cover.clone(),
            grid_cells: carousel.grid_cells,
            snapshots: carousel.snapshots.clone(),
            library_photos: Vec::new(),
            next_photo_id: 1,
        };
        let file_name = zip_file_name(&packaged.name);
        #[cfg(target_arch = "wasm32")]
        {
            self.sharing = true;
            self.status = "Sharing…".to_string();
            let tx = self.photo_tx.clone();
            crate::host::spawn(move || {
                let result = carousel_package(&packaged).and_then(|bytes| {
                    crate::host::download(&file_name, &bytes)?;
                    Ok(format!("Downloaded {file_name}"))
                });
                let _ = tx.send(IncomingPhoto::Shared(result));
            });
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Some(path) =
                crate::host::save_path("Share carousel", "Carousel", &["zip"], &file_name)
            else {
                return;
            };
            self.sharing = true;
            self.status = "Sharing…".to_string();
            let tx = self.photo_tx.clone();
            crate::host::spawn(move || {
                let result = carousel_package(&packaged)
                    .and_then(|bytes| {
                        std::fs::write(&path, bytes).map_err(|error| error.to_string())
                    })
                    .map(|()| format!("Shared {}", path.display()));
                let _ = tx.send(IncomingPhoto::Shared(result));
            });
        }
    }

    pub(super) fn import_package(&mut self) {
        if self.importing {
            return;
        }
        self.importing = true;
        self.status = "Importing…".to_string();
        let tx = self.photo_tx.clone();
        crate::host::pick_file("Import carousel", "Carousel", &["zip"], move |picked| {
            let Some(picked) = picked else {
                let _ = tx.send(IncomingPhoto::Imported(None));
                return;
            };
            let tx = tx.clone();
            crate::host::spawn(move || {
                let result = match picked {
                    PickedFile::Path(path) => crate::disk::read(&path)
                        .map_err(|error| format!("Could not read {}: {error}", path.display()))
                        .and_then(|bytes| read_carousel_package(&bytes)),
                    PickedFile::Bytes { bytes, .. } => read_carousel_package(&bytes),
                };
                let _ = tx.send(IncomingPhoto::Imported(Some(result)));
            });
        });
    }

    pub(super) fn refresh_paste_offer(&mut self, ctx: &egui::Context) {
        let focused = ctx.input(|input| input.viewport().focused.unwrap_or(false));
        if cfg!(windows) {
            self.paste_stamp = clipboard_image_stamp();
        } else if focused && !self.paste_focused {
            self.paste_look = self.paste_look.wrapping_add(1);
            self.paste_stamp = clipboard_has_image().then_some(self.paste_look);
        }
        self.paste_focused = focused;
    }

    pub(super) fn paste_ready(&self) -> bool {
        let Route::Carousel(carousel_id) = self.route else {
            return false;
        };
        let Some(frame_id) = self.selected else {
            return false;
        };
        if self.loading.contains_key(&(carousel_id, frame_id)) {
            return false;
        }
        let Some(stamp) = self.paste_stamp else {
            return false;
        };
        self.paste_mark != Some((stamp, frame_id))
    }

    #[cfg(target_arch = "wasm32")]
    pub(super) fn paste_hit(&mut self, ctx: &egui::Context, pasted: Option<Arc<egui::ColorImage>>) {
        if let Some(image) = pasted {
            self.paste_pixels(ctx, &image);
        } else {
            self.toast("Copy an image first");
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn paste_hit(
        &mut self,
        ctx: &egui::Context,
        _pasted: Option<Arc<egui::ColorImage>>,
    ) {
        self.paste_clipboard(ctx);
    }

    #[cfg(target_arch = "wasm32")]
    fn paste_pixels(&mut self, ctx: &egui::Context, image: &egui::ColorImage) {
        let mut rgba = Vec::with_capacity(image.pixels.len() * 4);
        for pixel in &image.pixels {
            rgba.extend_from_slice(&pixel.to_array());
        }
        let width = image.size[0];
        let height = image.size[1];
        self.spawn_paste(ctx, move || pasted_image(width, height, &rgba));
    }

    pub(super) fn paste_clipboard(&mut self, ctx: &egui::Context) {
        self.spawn_paste(ctx, clipboard_image);
    }

    fn spawn_paste(
        &mut self,
        ctx: &egui::Context,
        load: impl FnOnce() -> Result<crate::library::Blob, String> + Send + 'static,
    ) {
        let Route::Carousel(carousel_id) = self.route else {
            return;
        };
        let Some(frame_id) = self.selected else {
            self.toast("Select a frame");
            return;
        };
        if self.loading.contains_key(&(carousel_id, frame_id)) {
            return;
        }
        let token = self.next_token();
        self.loading.insert((carousel_id, frame_id), token);
        self.paste_job = Some((token, self.paste_stamp.unwrap_or(0), frame_id));
        self.status = "Pasting photo…".to_string();
        let tx = self.photo_tx.clone();
        crate::host::spawn(move || {
            let _ = tx.send(IncomingPhoto::Decoded {
                token,
                target: DecodeTarget::Frame {
                    carousel_id,
                    frame_id,
                },
                result: load(),
            });
        });
        ctx.request_repaint();
    }

    pub(super) fn finish_paste_job(&mut self, token: u64, frame_id: FrameId, placed: bool) {
        let Some((job_token, _, job_frame)) = self.paste_job else {
            return;
        };
        if job_token != token || job_frame != frame_id {
            return;
        }
        self.paste_job = None;
        if placed {
            let stamp = self.paste_stamp.unwrap_or(0);
            self.paste_mark = Some((stamp, frame_id));
        }
    }

    pub(super) fn refresh_open_carousel_cover(&mut self) {
        let Route::Carousel(carousel_id) = self.route else {
            return;
        };
        let Some(carousel) = self
            .library
            .carousels
            .iter()
            .find(|carousel| carousel.id == carousel_id)
        else {
            return;
        };
        if carousel.disk.is_empty() && carousel.photos.is_empty() {
            return;
        }
        let layout = carousel.layout.clone();
        let images: FrameImages = carousel
            .photos
            .iter()
            .map(|(frame_id, blob)| (*frame_id, blob.thumb()))
            .collect();
        let image = carousel_preview_image(&layout, &images);
        let Ok(cover) = crate::library::blob_from_cover_image(&image) else {
            return;
        };
        self.library.set_cover(carousel_id, cover);
        self.cover_textures.remove(&carousel_id);
        self.cover_pending.remove(&carousel_id);
    }
}

impl PudduScrollApp {
    pub(super) fn start_export(&mut self) {
        #[cfg(target_arch = "wasm32")]
        {
            self.launch_download();
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Some(dir) = self.pick_export_folder() else {
                return;
            };
            self.use_export_folder(dir);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn export_saved_folder(&mut self) {
        match self.settings.folder.clone() {
            Some(dir) if dir.is_dir() => self.export_into(dir),
            _ => {
                self.settings.folder = None;
                self.save_settings();
                self.toast("Choose a folder");
                self.start_export();
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn pick_export_folder(&self) -> Option<PathBuf> {
        let mut dialog = rfd::FileDialog::new();
        if let Some(dir) = &self.settings.folder
            && dir.is_dir()
        {
            dialog = dialog.set_directory(dir);
        }
        dialog.pick_folder()
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn use_export_folder(&mut self, dir: PathBuf) {
        if self.settings.folder.as_ref() != Some(&dir) {
            self.settings.folder = Some(dir.clone());
            self.save_settings();
        }
        self.export_into(dir);
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn export_into(&mut self, dir: PathBuf) {
        let name = self.item_name();
        let Some(count) = self.layout().map(|layout| layout.canvas_count) else {
            return;
        };
        let existing = existing_export_files(&dir, &name, self.settings.format, count);
        if !existing.is_empty() {
            self.overwrite_names = existing;
            self.overwrite_dir = Some(dir);
            return;
        }
        self.launch_export(dir);
    }

    pub(super) fn confirm_overwrite(&mut self) {
        let Some(dir) = self.overwrite_dir.take() else {
            return;
        };
        self.overwrite_names.clear();
        self.launch_export(dir);
    }

    pub(super) fn cancel_overwrite(&mut self) {
        self.overwrite_dir = None;
        self.overwrite_names.clear();
    }

    fn launch_export(&mut self, dir: PathBuf) {
        let name = self.item_name();
        self.launch_job(move |encoded, format| save_folder(&dir, &name, encoded, format));
    }

    #[cfg(target_arch = "wasm32")]
    fn launch_download(&mut self) {
        let name = self.item_name();
        let file_name = zip_file_name(&name);
        self.launch_job(move |encoded, format| {
            let bytes = zip_slides(&name, encoded, format)?;
            crate::host::download(&file_name, &bytes)?;
            Ok(format!("Downloaded {file_name}"))
        });
    }

    fn launch_job(
        &mut self,
        finish: impl FnOnce(
            &[pudduscroll_core::EncodedCanvas],
            pudduscroll_core::ExportFormat,
        ) -> Result<String, String>
        + Send
        + 'static,
    ) {
        let Some(layout) = self.layout().cloned() else {
            return;
        };
        let quality = self.settings.quality;
        let format = self.settings.format;
        let (tx, rx) = mpsc::channel();
        self.exporting = true;
        self.export_done = 0;
        self.status = "Exporting…".to_string();
        self.export_rx = Some(rx);
        let estimated = self
            .estimate_canvases
            .take()
            .filter(|_| self.estimate_for == Some((self.geometry_revision, quality, format)));
        if let Some(canvases) = estimated {
            crate::host::spawn(move || {
                let _ = tx.send(ExportUpdate::Saving);
                let _ = tx.send(ExportUpdate::Finished(finish(&canvases, format)));
            });
            return;
        }
        let encoded = self.original_sources();
        let progress = tx.clone();
        crate::host::spawn(move || {
            let outcome = (|| {
                let _ = progress.send(ExportUpdate::Exporting {
                    done: 0,
                    total: layout.canvas_count,
                });
                let encoded = export_layout_canvases_streaming(
                    &layout,
                    ExportSettings {
                        width: layout_export_width(&layout),
                        quality,
                        format,
                    },
                    |frame_id| match encoded.get(&frame_id) {
                        Some(source) => source.load().map(Some).map_err(ExportError::Encode),
                        None => Ok(None),
                    },
                    &|done, total| {
                        let _ = progress.send(ExportUpdate::Exporting { done, total });
                    },
                )
                .map_err(|error| error.to_string())?;
                let _ = progress.send(ExportUpdate::Saving);
                finish(&encoded, format)
            })();
            let _ = tx.send(ExportUpdate::Finished(outcome));
        });
    }
}

pub(super) enum PreviewSource {
    Ready(Arc<image::RgbaImage>),
    Decode {
        source: ImageSource,
        fallback: Arc<image::RgbaImage>,
    },
}

pub(super) fn resolve_preview_images(sources: HashMap<FrameId, PreviewSource>) -> FrameImages {
    sources
        .into_iter()
        .map(|(frame_id, source)| {
            let image = match source {
                PreviewSource::Ready(proxy) => proxy,
                PreviewSource::Decode { source, fallback } => {
                    decode_display_proxy(&source).unwrap_or(fallback)
                }
            };
            (frame_id, image)
        })
        .collect()
}

enum SourceBytes {
    Memory(Arc<[u8]>),
    Disk(PathBuf),
}

impl SourceBytes {
    fn load(&self) -> Result<Arc<[u8]>, String> {
        match self {
            SourceBytes::Memory(bytes) => Ok(Arc::clone(bytes)),
            SourceBytes::Disk(path) => crate::disk::read(path)
                .map(Arc::from)
                .map_err(|error| format!("Could not read {}: {error}", path.display())),
        }
    }
}

fn save_folder(
    dir: &Path,
    name: &str,
    encoded: &[EncodedCanvas],
    format: ExportFormat,
) -> Result<String, String> {
    let count = encoded.len();
    write_canvases(dir, name, format, encoded).map_err(|error: ExportError| error.to_string())?;
    let sample = canvas_file_name(name, 0, format);
    Ok(format!(
        "Exported {count} images to {} ({sample})",
        dir.display()
    ))
}

#[cfg(target_arch = "wasm32")]
fn zip_slides(
    name: &str,
    canvases: &[EncodedCanvas],
    format: ExportFormat,
) -> Result<Vec<u8>, String> {
    use std::io::{Cursor, Write};

    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for (index, canvas) in canvases.iter().enumerate() {
        writer
            .start_file(canvas_file_name(name, index, format), options)
            .map_err(|error| format!("Could not pack the export: {error}"))?;
        writer
            .write_all(&canvas.bytes)
            .map_err(|error| format!("Could not pack the export: {error}"))?;
    }
    writer
        .finish()
        .map_err(|error| format!("Could not pack the export: {error}"))
        .map(Cursor::into_inner)
}

fn zip_file_name(name: &str) -> String {
    let mut file = String::new();
    for ch in name.chars() {
        if matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || ch.is_control() {
            file.push('-');
        } else {
            file.push(ch);
        }
    }
    let file = file.trim().trim_end_matches(['.', ' ']);
    if file.is_empty() {
        "carousel.zip".to_string()
    } else {
        format!("{file}.zip")
    }
}
