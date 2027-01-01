use std::sync::Arc;
use std::sync::mpsc::{self, TryRecvError};
use std::time::Duration;

use eframe::egui;
use pudduscroll_core::FrameId;
use web_time::Instant;

use crate::host::PickedFile;
use crate::library::{Library, blob_from_bytes, load_blob_in_memory};

use super::draw::texture_from_preview;
use super::{
    DecodeTarget, EstimateMsg, EstimateUpdate, ExportUpdate, IncomingPhoto, PendingUpload,
    PhotoAsset, PudduScrollApp, Route,
};

impl PudduScrollApp {
    pub(super) fn poll_jobs(&mut self, ctx: &egui::Context) {
        #[cfg(target_arch = "wasm32")]
        super::session::drive_saver();
        if let Some(error) = crate::disk::take_error() {
            self.toast(error);
        }
        while let Ok(message) = self.photo_rx.try_recv() {
            self.apply_incoming(message);
        }
        if let Some(msg) = self.poll_estimate() {
            self.apply_estimate_result(msg);
        }
        self.schedule_or_spawn_estimate(ctx);
        self.poll_export();
        self.poll_update(ctx);
        self.upload_one(ctx);
        if !self.library_ready || self.photos_busy() {
            ctx.request_repaint_after(Duration::from_millis(16));
        } else if self.estimate_rx.is_some() || self.export_rx.is_some() {
            ctx.request_repaint_after(Duration::from_millis(40));
        }
    }

    fn apply_estimate_result(&mut self, msg: EstimateMsg) {
        if msg.geometry != self.geometry_revision
            || msg.quality != self.settings.quality
            || msg.format != self.settings.format
        {
            return;
        }
        match msg.result {
            Ok(canvases) => {
                let bytes: usize = canvases.iter().map(|canvas| canvas.bytes.len()).sum();
                self.estimate_mb = Some(bytes as f64 / 1_048_576.0);
                self.estimate_for = Some((msg.geometry, msg.quality, msg.format));
                self.estimate_canvases = Some(canvases);
            }
            Err(error) => {
                self.toast(error);
                self.estimate_mb = None;
                self.estimate_canvases = None;
            }
        }
    }

    fn schedule_or_spawn_estimate(&mut self, ctx: &egui::Context) {
        let estimate_current = self.estimate_for
            == Some((
                self.geometry_revision,
                self.settings.quality,
                self.settings.format,
            ));
        if !self.export_open || self.estimate_rx.is_some() || estimate_current {
            return;
        }
        match self.estimate_after {
            Some(at) if Instant::now() >= at => self.spawn_estimate(),
            Some(at) => {
                ctx.request_repaint_after(at.saturating_duration_since(Instant::now()));
            }
            None => {
                self.schedule_estimate();
                ctx.request_repaint_after(Duration::from_millis(280));
            }
        }
    }

    fn poll_update(&mut self, ctx: &egui::Context) {
        let (events, waiting) = self.drain_update();
        let mut close = false;
        for event in events {
            match event {
                crate::update::Event::Available(offer) => {
                    self.update_offer = Some(offer);
                }
                crate::update::Event::Installing(version) => {
                    self.update_offer = None;
                    self.status = format!("Updating to {version}…");
                    self.toast(format!("Updating to {version}…"));
                }
                crate::update::Event::Restart => close = true,
                crate::update::Event::Failed(message) => {
                    if self.status.starts_with("Updating to ") {
                        self.status.clear();
                    }
                    self.toast(message);
                    self.update_rx = None;
                }
            }
        }
        if close {
            self.update_rx = None;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if waiting && self.update_rx.is_some() {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
    }

    pub(super) fn begin_update(&mut self) {
        let Some(offer) = self.update_offer.take() else {
            return;
        };
        self.update_rx = Some(crate::update::apply(offer));
    }

    fn drain_update(&mut self) -> (Vec<crate::update::Event>, bool) {
        let mut events = Vec::new();
        let mut waiting = false;
        let mut closed = false;
        if let Some(rx) = &self.update_rx {
            loop {
                match rx.try_recv() {
                    Ok(event) => events.push(event),
                    Err(TryRecvError::Empty) => {
                        waiting = true;
                        break;
                    }
                    Err(TryRecvError::Disconnected) => {
                        closed = true;
                        break;
                    }
                }
            }
        }
        if closed {
            self.update_rx = None;
        }
        (events, waiting)
    }

    fn poll_estimate(&mut self) -> Option<EstimateMsg> {
        let (updates, closed) = drain_channel(self.estimate_rx.as_ref());
        let mut ready = None;
        for update in updates {
            match update {
                EstimateUpdate::Slide { done, total } => {
                    if done >= self.estimate_done {
                        self.estimate_done = done;
                        self.estimate_label = slide_progress_label("Estimating", done, total);
                    }
                }
                EstimateUpdate::Ready(msg) => ready = Some(msg),
            }
        }
        if closed || ready.is_some() {
            self.estimate_rx = None;
            if ready.is_some() {
                self.estimate_label.clear();
            }
        }
        ready
    }

    fn poll_export(&mut self) {
        let (updates, closed) = drain_channel(self.export_rx.as_ref());
        let mut finished = None;
        for update in updates {
            match update {
                ExportUpdate::Exporting { done, total } => {
                    if done >= self.export_done {
                        self.export_done = done;
                        self.status = slide_progress_label("Exporting", done, total);
                    }
                }
                ExportUpdate::Saving => {
                    self.status = "Saving…".to_string();
                }
                ExportUpdate::Finished(result) => finished = Some(result),
            }
        }
        if closed && finished.is_none() {
            finished = Some(Err("Export stopped before it finished.".to_string()));
        }
        if let Some(result) = finished {
            self.export_rx = None;
            self.exporting = false;
            match result {
                Ok(message) => self.status = message,
                Err(error) => {
                    self.status.clear();
                    self.toast(error);
                }
            }
        }
    }

    pub(super) fn photos_busy(&self) -> bool {
        !self.library_ready
            || !self.loading.is_empty()
            || !self.cover_pending.is_empty()
            || !self.library_thumb_pending.is_empty()
            || self.preview_job.is_some()
            || !self.pending_uploads.is_empty()
    }

    pub(super) fn next_token(&mut self) -> u64 {
        self.load_token = self.load_token.wrapping_add(1);
        self.load_token
    }

    pub(super) fn forget_load(&mut self, id: FrameId) {
        if let Route::Carousel(carousel_id) = self.route {
            self.loading.remove(&(carousel_id, id));
        }
    }
}

impl PudduScrollApp {
    pub(super) fn apply_incoming(&mut self, message: IncomingPhoto) {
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
            IncomingPhoto::PhonePreview {
                revision,
                index,
                image,
            } => {
                if self.preview_job == Some((revision, index)) {
                    self.pending_uploads.push_back(PendingUpload::Phone {
                        revision,
                        index,
                        image,
                    });
                }
            }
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

    fn apply_chosen(&mut self, target: DecodeTarget, picked: PickedFile) {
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

    pub(super) fn apply_decoded(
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

    pub(super) fn finish_frame_photo(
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

impl PudduScrollApp {
    pub(super) fn queue_cover(&mut self, template_id: u64, proxy: Arc<image::RgbaImage>) {
        let token = self.next_token();
        self.cover_pending.insert(template_id, token);
        self.pending_uploads.push_back(PendingUpload::Cover {
            template_id,
            token,
            proxy,
        });
    }

    fn upload_one(&mut self, ctx: &egui::Context) {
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
            PendingUpload::Phone {
                revision,
                index,
                image,
            } => self.upload_phone(ctx, revision, index, &image),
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

    fn upload_phone(
        &mut self,
        ctx: &egui::Context,
        revision: u64,
        index: usize,
        image: &image::RgbaImage,
    ) -> bool {
        let current = self.preview_job == Some((revision, index));
        if !self.export_open || self.geometry_revision != revision || self.preview_index != index {
            if current {
                self.preview_job = None;
            }
            return false;
        }
        self.preview_texture = Some(texture_from_preview(
            ctx,
            format!("preview-{revision}-{index}"),
            image,
        ));
        self.preview_key = Some((revision, index));
        self.preview_job = None;
        true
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

    pub(super) fn reload_assets(&mut self, ctx: &egui::Context) {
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
    tx: &std::sync::mpsc::Sender<IncomingPhoto>,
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

fn drain_channel<T>(rx: Option<&mpsc::Receiver<T>>) -> (Vec<T>, bool) {
    let Some(rx) = rx else {
        return (Vec::new(), false);
    };
    let mut updates = Vec::new();
    loop {
        match rx.try_recv() {
            Ok(update) => updates.push(update),
            Err(mpsc::TryRecvError::Empty) => return (updates, false),
            Err(mpsc::TryRecvError::Disconnected) => return (updates, true),
        }
    }
}

fn slide_progress_label(verb: &str, done: usize, total: usize) -> String {
    if done == 0 {
        if total == 1 {
            format!("{verb} 1 slide")
        } else {
            format!("{verb} {total} slides")
        }
    } else {
        format!("{verb} {done} of {total}")
    }
}
