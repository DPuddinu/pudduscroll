use std::sync::Arc;

use eframe::egui;
use pudduscroll_core::FrameId;

use crate::ui::draw::texture_from_preview;
use crate::ui::{PendingUpload, PhotoAsset, PudduScrollApp, Route};

impl PudduScrollApp {
    pub(in crate::ui) fn queue_cover(&mut self, template_id: u64, proxy: Arc<image::RgbaImage>) {
        let token = self.next_token();
        self.cover_pending.insert(template_id, token);
        self.pending_uploads.push_back(PendingUpload::Cover {
            template_id,
            token,
            proxy,
        });
    }

    pub(super) fn upload_one(&mut self, ctx: &egui::Context) {
        while let Some(pending) = self.pending_uploads.pop_front() {
            if self.apply_upload(ctx, pending) {
                return;
            }
        }
    }

    fn apply_upload(&mut self, ctx: &egui::Context, pending: PendingUpload) -> bool {
        match pending {
            PendingUpload::Frame {
                carousel_id,
                frame_id,
                token,
                uid,
                name,
                proxy,
            } => self.upload_frame(ctx, carousel_id, frame_id, token, uid, &name, &proxy),
            PendingUpload::Cover {
                template_id,
                token,
                proxy,
            } => self.upload_cover(ctx, template_id, token, &proxy),
            PendingUpload::LibraryThumb {
                carousel_id,
                photo_id,
                image,
            } => self.upload_library_thumb(ctx, carousel_id, photo_id, &image),
        }
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "mirrors PendingUpload::Frame fields directly"
    )]
    fn upload_frame(
        &mut self,
        ctx: &egui::Context,
        carousel_id: u64,
        frame_id: FrameId,
        token: u64,
        uid: u64,
        name: &str,
        proxy: &image::RgbaImage,
    ) -> bool {
        if self.loading.get(&(carousel_id, frame_id)) != Some(&token) {
            return false;
        }
        if self.route != Route::Carousel(carousel_id) {
            self.loading.remove(&(carousel_id, frame_id));
            return false;
        }
        let texture = texture_from_preview(ctx, name, proxy);
        self.assets.insert(frame_id, PhotoAsset { texture, uid });
        self.loading.remove(&(carousel_id, frame_id));
        if let Some(carousel) = self
            .library
            .carousels
            .iter_mut()
            .find(|carousel| carousel.id == carousel_id)
            && let Some(blob) = carousel.photos.get_mut(&frame_id)
            && blob.uid == uid
        {
            blob.release_proxy();
        }
        true
    }

    fn upload_cover(
        &mut self,
        ctx: &egui::Context,
        template_id: u64,
        token: u64,
        proxy: &image::RgbaImage,
    ) -> bool {
        if self.cover_pending.get(&template_id) != Some(&token) {
            return false;
        }
        let present = self
            .library
            .templates
            .iter()
            .any(|template| template.id == template_id)
            || self
                .library
                .carousels
                .iter()
                .any(|carousel| carousel.id == template_id);
        if present {
            self.cover_textures.insert(
                template_id,
                texture_from_preview(ctx, format!("cover-{template_id}"), proxy),
            );
        }
        self.cover_pending.remove(&template_id);
        present
    }

    fn upload_library_thumb(
        &mut self,
        ctx: &egui::Context,
        carousel_id: u64,
        photo_id: u64,
        image: &image::RgbaImage,
    ) -> bool {
        let key = (carousel_id, photo_id);
        if !self.library_thumb_pending.remove(&key) || self.route != Route::Carousel(carousel_id) {
            return false;
        }
        let present = self
            .library
            .carousels
            .iter()
            .find(|carousel| carousel.id == carousel_id)
            .is_some_and(|carousel| {
                carousel
                    .library_photos
                    .iter()
                    .any(|item| item.id == photo_id)
            });
        if present {
            let texture = texture_from_preview(ctx, format!("lib-{carousel_id}-{photo_id}"), image);
            self.library_textures.insert(key, texture);
        }
        present
    }
}
