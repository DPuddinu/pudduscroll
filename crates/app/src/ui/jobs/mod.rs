mod decode;
mod incoming;
mod reload;
mod uploads;

use std::sync::mpsc::{self, TryRecvError};
use std::time::Duration;

use eframe::egui;
use pudduscroll_core::FrameId;
use web_time::Instant;

use crate::ui::{EstimateMsg, EstimateUpdate, ExportUpdate, PudduScrollApp, Route};

impl PudduScrollApp {
    pub(in crate::ui) fn poll_jobs(&mut self, ctx: &egui::Context) {
        #[cfg(target_arch = "wasm32")]
        crate::ui::session::drive_saver();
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

    pub(in crate::ui) fn begin_update(&mut self) {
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

    pub(in crate::ui) fn photos_busy(&self) -> bool {
        !self.library_ready
            || !self.loading.is_empty()
            || !self.cover_pending.is_empty()
            || !self.library_thumb_pending.is_empty()
            || !self.pending_uploads.is_empty()
    }

    pub(in crate::ui) fn next_token(&mut self) -> u64 {
        self.load_token = self.load_token.wrapping_add(1);
        self.load_token
    }

    pub(in crate::ui) fn forget_load(&mut self, id: FrameId) {
        if let Route::Carousel(carousel_id) = self.route {
            self.loading.remove(&(carousel_id, id));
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
