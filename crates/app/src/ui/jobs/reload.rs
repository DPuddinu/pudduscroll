use std::sync::mpsc::Sender;

use eframe::egui;
use pudduscroll_core::FrameId;

use crate::ui::{DecodeTarget, IncomingPhoto, PendingUpload, PudduScrollApp, Route};

impl PudduScrollApp {
    pub(in crate::ui) fn reload_assets(&mut self, ctx: &egui::Context) {
        self.library_thumb_pending.clear();
        self.pending_uploads.retain(|pending| {
            !matches!(
                pending,
                PendingUpload::Frame { .. } | PendingUpload::LibraryThumb { .. }
            )
        });
        let Route::Carousel(carousel_id) = self.route else {
            self.assets.clear();
            return;
        };
        let Some(carousel) = self
            .library
            .carousels
            .iter()
            .find(|carousel| carousel.id == carousel_id)
        else {
            self.assets.clear();
            return;
        };
        self.assets.retain(|frame_id, asset| {
            carousel
                .photos
                .get(frame_id)
                .is_some_and(|blob| blob.uid == asset.uid)
        });
        let mut loaded = Vec::new();
        let mut reload_proxy = Vec::new();
        for (frame_id, blob) in &carousel.photos {
            if self.assets.contains_key(frame_id) {
                continue;
            }
            if let Some(proxy) = blob.proxy() {
                loaded.push((*frame_id, blob.uid, blob.name.clone(), proxy));
            } else {
                reload_proxy.push((*frame_id, blob.uid, blob.name.clone(), blob.image_source()));
            }
        }
        let missing: Vec<(FrameId, crate::library::PhotoDisk, String)> = carousel
            .disk
            .iter()
            .filter(|(frame_id, _)| !carousel.photos.contains_key(frame_id))
            .map(|(frame_id, meta)| {
                let name = carousel
                    .layout
                    .frame(*frame_id)
                    .and_then(|frame| frame.photo.as_ref())
                    .map_or_else(
                        || format!("photo-{}", frame_id.0),
                        |photo| photo.name.clone(),
                    );
                (*frame_id, meta.clone(), name)
            })
            .collect();
        for (frame_id, uid, name, proxy) in loaded {
            if self.loading.contains_key(&(carousel_id, frame_id)) {
                continue;
            }
            let token = self.next_token();
            self.loading.insert((carousel_id, frame_id), token);
            self.pending_uploads.push_back(PendingUpload::Frame {
                carousel_id,
                frame_id,
                token,
                uid,
                name,
                proxy,
            });
        }
        for (frame_id, uid, name, source) in reload_proxy {
            if self.loading.contains_key(&(carousel_id, frame_id)) {
                continue;
            }
            let token = self.next_token();
            self.loading.insert((carousel_id, frame_id), token);
            let tx = self.photo_tx.clone();
            crate::host::spawn(move || {
                let result = crate::library::decode_display_proxy(&source);
                let _ = tx.send(IncomingPhoto::FrameProxy {
                    carousel_id,
                    frame_id,
                    token,
                    uid,
                    name,
                    result,
                });
            });
        }
        let mut queued_missing = Vec::new();
        for (frame_id, meta, name) in missing {
            if self.loading.contains_key(&(carousel_id, frame_id)) {
                continue;
            }
            let token = self.next_token();
            self.loading.insert((carousel_id, frame_id), token);
            queued_missing.push((frame_id, meta, name, token));
        }
        if !queued_missing.is_empty() {
            let tx = self.photo_tx.clone();
            crate::host::spawn(move || {
                load_missing_frames_bounded(carousel_id, queued_missing, &tx);
            });
        }
        ctx.request_repaint();
    }
}

fn load_missing_frames_bounded(
    carousel_id: u64,
    jobs: Vec<(FrameId, crate::library::PhotoDisk, String, u64)>,
    tx: &Sender<IncomingPhoto>,
) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::sync::Mutex;
        let workers = std::thread::available_parallelism()
            .map_or(2, |count| count.get().clamp(1, 3))
            .min(jobs.len());
        if workers <= 1 {
            for (frame_id, meta, name, token) in jobs {
                let result = crate::library::load_frame_photo(carousel_id, frame_id, &meta, &name);
                let _ = tx.send(IncomingPhoto::Decoded {
                    token,
                    target: DecodeTarget::DiskFrame {
                        carousel_id,
                        frame_id,
                    },
                    result,
                });
            }
            return;
        }
        let queue = Mutex::new(jobs.into_iter());
        std::thread::scope(|scope| {
            for _ in 0..workers {
                let queue = &queue;
                scope.spawn(move || {
                    loop {
                        let next = queue
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .next();
                        let Some((frame_id, meta, name, token)) = next else {
                            break;
                        };
                        let result =
                            crate::library::load_frame_photo(carousel_id, frame_id, &meta, &name);
                        let _ = tx.send(IncomingPhoto::Decoded {
                            token,
                            target: DecodeTarget::DiskFrame {
                                carousel_id,
                                frame_id,
                            },
                            result,
                        });
                    }
                });
            }
        });
    }
    #[cfg(target_arch = "wasm32")]
    {
        for (frame_id, meta, name, token) in jobs {
            let result = crate::library::load_frame_photo(carousel_id, frame_id, &meta, &name);
            let _ = tx.send(IncomingPhoto::Decoded {
                token,
                target: DecodeTarget::DiskFrame {
                    carousel_id,
                    frame_id,
                },
                result,
            });
        }
    }
}
