use eframe::egui;
use pudduscroll_core::{FrameId, FrameImages};

use crate::host::PickedFile;
use crate::library::{
    Carousel, carousel_package, direct_image_url, linked_image, read_carousel_package,
};
use crate::ui::draw::carousel_preview_image;
use crate::ui::{DecodeTarget, IncomingPhoto, PudduScrollApp, Route};

use super::zip_file_name;

impl PudduScrollApp {
    pub(in crate::ui) fn fill_frame(&mut self, ctx: &egui::Context, id: FrameId) {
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

    pub(in crate::ui) fn pick_image(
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

    pub(in crate::ui) fn spawn_link(
        &mut self,
        ctx: &egui::Context,
        frame_id: FrameId,
        url: String,
    ) {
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

    pub(in crate::ui) fn share_carousel(&mut self) {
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

    pub(in crate::ui) fn import_package(&mut self) {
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

    pub(in crate::ui) fn refresh_open_carousel_cover(&mut self) {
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
