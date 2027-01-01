use std::sync::Arc;

use pudduscroll_core::FrameId;

use crate::library::Library;
use crate::ui::{IncomingPhoto, PendingUpload, PudduScrollApp, Route};

impl PudduScrollApp {
    pub(in crate::ui) fn apply_incoming(&mut self, message: IncomingPhoto) {
        match message {
            IncomingPhoto::Library(result) => self.apply_library(result),
            IncomingPhoto::Chosen { target, picked } => self.apply_chosen(target, picked),
            IncomingPhoto::Decoded {
                token,
                target,
                result,
            } => self.apply_decoded(token, target, result),
            IncomingPhoto::FrameProxy {
                carousel_id,
                frame_id,
                token,
                uid,
                name,
                result,
            } => self.apply_frame_proxy(carousel_id, frame_id, token, uid, name, result),
            IncomingPhoto::Saved { generation, result } => self.apply_saved(generation, result),
            IncomingPhoto::Shared(result) => self.apply_shared(result),
            IncomingPhoto::Imported(result) => self.apply_imported(result),
            IncomingPhoto::LibraryThumb {
                carousel_id,
                photo_id,
                image,
            } => self.apply_library_thumb(carousel_id, photo_id, image),
        }
    }

    fn apply_frame_proxy(
        &mut self,
        carousel_id: u64,
        frame_id: FrameId,
        token: u64,
        uid: u64,
        name: String,
        result: Result<Arc<image::RgbaImage>, String>,
    ) {
        if self.loading.get(&(carousel_id, frame_id)) != Some(&token) {
            return;
        }
        match result {
            Ok(proxy) => {
                if self.route == Route::Carousel(carousel_id) {
                    self.pending_uploads.push_back(PendingUpload::Frame {
                        carousel_id,
                        frame_id,
                        token,
                        uid,
                        name,
                        proxy,
                    });
                } else {
                    self.loading.remove(&(carousel_id, frame_id));
                }
            }
            Err(error) => {
                self.loading.remove(&(carousel_id, frame_id));
                self.toast(error);
            }
        }
    }

    fn apply_saved(&mut self, generation: u64, result: Result<(), String>) {
        match result {
            Ok(()) => {
                self.library
                    .stored_generation(generation, &crate::library::library_directory());
                #[cfg(not(target_arch = "wasm32"))]
                self.release_history_saved_bytes();
            }
            Err(error) => self.toast(error),
        }
    }

    fn apply_shared(&mut self, result: Result<String, String>) {
        self.sharing = false;
        match result {
            Ok(message) => self.status = message,
            Err(error) => {
                self.status.clear();
                self.toast(error);
            }
        }
    }

    fn apply_imported(&mut self, result: Option<Result<crate::library::Carousel, String>>) {
        self.importing = false;
        let Some(result) = result else {
            self.status.clear();
            return;
        };
        match result {
            Ok(carousel) => {
                let name = carousel.name.clone();
                self.library.import_carousel(carousel);
                self.note_geometry();
                self.status = format!("{name} imported");
            }
            Err(error) => {
                self.status.clear();
                self.toast(error);
            }
        }
    }

    fn apply_library_thumb(
        &mut self,
        carousel_id: u64,
        photo_id: u64,
        image: Result<image::RgbaImage, String>,
    ) {
        if self.route != Route::Carousel(carousel_id)
            || !self
                .library_thumb_pending
                .contains(&(carousel_id, photo_id))
        {
            return;
        }
        match image {
            Ok(image) => {
                self.pending_uploads.push_back(PendingUpload::LibraryThumb {
                    carousel_id,
                    photo_id,
                    image,
                });
            }
            Err(error) => {
                self.library_thumb_pending.remove(&(carousel_id, photo_id));
                self.toast(error);
            }
        }
    }

    fn apply_library(&mut self, result: Result<Library, String>) {
        if self.library_ready {
            return;
        }
        match result {
            Ok(library) => {
                #[cfg(target_arch = "wasm32")]
                {
                    self.settings = crate::settings::AppSettings::load();
                    self.rail_weights = self.settings.rail;
                }
                self.library = library;
                self.can_store = true;
            }
            Err(error) => {
                self.can_store = false;
                self.toast_persist(error);
            }
        }
        self.library_ready = true;
    }
}
