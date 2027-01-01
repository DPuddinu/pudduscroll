use pudduscroll_core::FrameId;

use crate::host::PickedFile;
use crate::library::{blob_from_bytes, load_blob_in_memory};
use crate::ui::{DecodeTarget, IncomingPhoto, PendingUpload, PudduScrollApp, Route};

impl PudduScrollApp {
    pub(super) fn apply_chosen(&mut self, target: DecodeTarget, picked: PickedFile) {
        let token = self.next_token();
        let (carousel_id, frame_id) = match target {
            DecodeTarget::Frame {
                carousel_id,
                frame_id,
            }
            | DecodeTarget::DiskFrame {
                carousel_id,
                frame_id,
            } => (carousel_id, frame_id),
            DecodeTarget::TrayPhoto { .. } => return,
        };
        if self.loading.contains_key(&(carousel_id, frame_id)) {
            return;
        }
        self.loading.insert((carousel_id, frame_id), token);
        self.status = "Loading photo…".to_string();
        let tx = self.photo_tx.clone();
        crate::host::spawn(move || {
            let result = match picked {
                PickedFile::Path(path) => load_blob_in_memory(&path),
                PickedFile::Bytes { name, bytes } => blob_from_bytes(&name, bytes),
            };
            let _ = tx.send(IncomingPhoto::Decoded {
                token,
                target,
                result,
            });
        });
    }

    pub(in crate::ui) fn apply_decoded(
        &mut self,
        token: u64,
        target: DecodeTarget,
        result: Result<crate::library::Blob, String>,
    ) {
        let (carousel_id, frame_id) = match target {
            DecodeTarget::Frame {
                carousel_id,
                frame_id,
            }
            | DecodeTarget::DiskFrame {
                carousel_id,
                frame_id,
            }
            | DecodeTarget::TrayPhoto {
                carousel_id,
                frame_id,
            } => (carousel_id, frame_id),
        };
        if self.loading.get(&(carousel_id, frame_id)) != Some(&token) {
            return;
        }
        match result {
            Ok(blob) => {
                let placed = match target {
                    DecodeTarget::Frame { .. } => {
                        self.finish_frame_photo(carousel_id, frame_id, token, blob)
                    }
                    DecodeTarget::DiskFrame { .. } => {
                        self.finish_disk_photo(carousel_id, frame_id, token, blob)
                    }
                    DecodeTarget::TrayPhoto { .. } => {
                        self.finish_tray_photo(carousel_id, frame_id, token, blob)
                    }
                };
                if !placed {
                    self.loading.remove(&(carousel_id, frame_id));
                }
                if matches!(target, DecodeTarget::Frame { .. }) {
                    self.finish_paste_job(token, frame_id, placed);
                }
            }
            Err(error) => {
                self.loading.remove(&(carousel_id, frame_id));
                self.status.clear();
                self.toast(error);
                if matches!(target, DecodeTarget::Frame { .. }) {
                    self.finish_paste_job(token, frame_id, false);
                }
            }
        }
    }

    fn finish_tray_photo(
        &mut self,
        carousel_id: u64,
        frame_id: FrameId,
        token: u64,
        blob: crate::library::Blob,
    ) -> bool {
        let exists = self.library.carousels.iter().any(|carousel| {
            carousel.id == carousel_id && carousel.layout.frame(frame_id).is_some()
        });
        if !exists {
            return false;
        }
        let name = blob.name.clone();
        let uid = blob.uid;
        let proxy = blob.screen();
        self.library.set_photo(carousel_id, frame_id, blob);
        let queued = self.route == Route::Carousel(carousel_id);
        if queued {
            self.pending_uploads.push_back(PendingUpload::Frame {
                carousel_id,
                frame_id,
                token,
                uid,
                name: name.clone(),
                proxy,
            });
            self.selected = Some(frame_id);
        }
        self.status = format!("{name} placed");
        self.note_geometry();
        queued
    }

    pub(in crate::ui) fn finish_frame_photo(
        &mut self,
        carousel_id: u64,
        frame_id: FrameId,
        token: u64,
        blob: crate::library::Blob,
    ) -> bool {
        let exists = self.library.carousels.iter().any(|carousel| {
            carousel.id == carousel_id && carousel.layout.frame(frame_id).is_some()
        });
        if !exists {
            return false;
        }
        let name = blob.name.clone();
        let uid = blob.uid;
        let proxy = blob.screen();
        self.checkpoint();
        self.library.set_photo(carousel_id, frame_id, blob);
        let queued = self.route == Route::Carousel(carousel_id);
        if queued {
            self.pending_uploads.push_back(PendingUpload::Frame {
                carousel_id,
                frame_id,
                token,
                uid,
                name: name.clone(),
                proxy,
            });
            self.selected = Some(frame_id);
        }
        self.status = format!("{name} added");
        self.note_geometry();
        queued
    }

    fn finish_disk_photo(
        &mut self,
        carousel_id: u64,
        frame_id: FrameId,
        token: u64,
        blob: crate::library::Blob,
    ) -> bool {
        let Some(carousel) = self
            .library
            .carousels
            .iter_mut()
            .find(|carousel| carousel.id == carousel_id)
        else {
            return false;
        };
        if carousel.layout.frame(frame_id).is_none() {
            return false;
        }
        let name = blob.name.clone();
        let uid = blob.uid;
        let proxy = blob.screen();
        carousel.photos.insert(frame_id, blob);
        if self.route != Route::Carousel(carousel_id) {
            return false;
        }
        self.pending_uploads.push_back(PendingUpload::Frame {
            carousel_id,
            frame_id,
            token,
            uid,
            name,
            proxy,
        });
        true
    }
}
