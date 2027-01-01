use std::sync::Arc;

use eframe::egui;
use pudduscroll_core::FrameId;

#[cfg(target_arch = "wasm32")]
use crate::library::pasted_image;
use crate::library::{clipboard_has_image, clipboard_image, clipboard_image_stamp};
use crate::ui::{DecodeTarget, IncomingPhoto, PudduScrollApp, Route};

impl PudduScrollApp {
    pub(in crate::ui) fn refresh_paste_offer(&mut self, ctx: &egui::Context) {
        let focused = ctx.input(|input| input.viewport().focused.unwrap_or(false));
        if cfg!(windows) {
            self.paste_stamp = clipboard_image_stamp();
        } else if focused && !self.paste_focused {
            self.paste_look = self.paste_look.wrapping_add(1);
            self.paste_stamp = clipboard_has_image().then_some(self.paste_look);
        }
        self.paste_focused = focused;
    }

    pub(in crate::ui) fn paste_ready(&self) -> bool {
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
    pub(in crate::ui) fn paste_hit(
        &mut self,
        ctx: &egui::Context,
        pasted: Option<Arc<egui::ColorImage>>,
    ) {
        if let Some(image) = pasted {
            self.paste_pixels(ctx, &image);
        } else {
            self.toast("Copy an image first");
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(in crate::ui) fn paste_hit(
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

    pub(in crate::ui) fn paste_clipboard(&mut self, ctx: &egui::Context) {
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

    pub(in crate::ui) fn finish_paste_job(&mut self, token: u64, frame_id: FrameId, placed: bool) {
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
}
