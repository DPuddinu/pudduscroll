use std::collections::HashMap;

use eframe::egui;
use web_time::Instant;

use crate::ui::history::{Edit, HISTORY_WINDOW, HistoryKind, HistoryPhoto, photo_stamp};
use crate::ui::{PudduScrollApp, Route};

impl PudduScrollApp {
    pub(in crate::ui) fn checkpoint(&mut self) {
        self.seal_drag();
        let Some(edit) = self.capture_edit() else {
            return;
        };
        self.history.checkpoint(edit);
        self.dismiss_undo_toasts();
    }

    pub(in crate::ui) fn edit_coalesced(&mut self, kind: HistoryKind) {
        let now = Instant::now();
        if self.history.absorb(kind, now, HISTORY_WINDOW) {
            return;
        }
        self.checkpoint();
        self.history.arm(kind, now);
    }

    pub(in crate::ui) fn edit_grid(&mut self, previous: i32, updated: i32) {
        let now = Instant::now();
        if self.history.absorb(HistoryKind::Grid, now, HISTORY_WINDOW) {
            self.set_grid_cells(updated);
            return;
        }
        self.set_grid_cells(previous);
        self.checkpoint();
        self.history.arm(HistoryKind::Grid, now);
        self.set_grid_cells(updated);
    }

    pub(in crate::ui) fn begin_history_drag(&mut self) {
        self.seal_drag();
        self.drag_origin = self.capture_edit();
    }

    pub(in crate::ui) fn seal_drag(&mut self) {
        let Some(before) = self.drag_origin.take() else {
            return;
        };
        let Some(current) = self.capture_edit() else {
            return;
        };
        if before.differs(&current) {
            self.history.checkpoint(before);
        }
    }

    pub(in crate::ui) fn zoom_origin(&mut self) -> Option<Edit> {
        let now = Instant::now();
        if self.history.absorb(HistoryKind::Zoom, now, HISTORY_WINDOW) {
            None
        } else {
            self.seal_drag();
            self.capture_edit()
        }
    }

    pub(in crate::ui) fn remember_zoom(&mut self, before: Option<Edit>) {
        let Some(before) = before else {
            return;
        };
        self.history.checkpoint(before);
        self.history.arm(HistoryKind::Zoom, Instant::now());
    }

    fn capture_edit(&self) -> Option<Edit> {
        let layout = self.layout()?.clone();
        let (photos, disk) = match self.route {
            Route::Carousel(id) => self
                .library
                .carousels
                .iter()
                .find(|carousel| carousel.id == id)
                .map(|carousel| {
                    let photos = carousel
                        .photos
                        .iter()
                        .map(|(frame_id, blob)| (*frame_id, HistoryPhoto::from_blob(blob)))
                        .collect();
                    (photos, carousel.disk.clone())
                })
                .unwrap_or_default(),
            Route::Home | Route::Template(_) => (HashMap::new(), HashMap::new()),
        };
        Some(Edit {
            layout,
            photos,
            disk,
            grid_cells: self.grid_cells(),
        })
    }

    fn restore_edit(&mut self, edit: Edit, ctx: &egui::Context) {
        let before = self.current_photo_stamp();
        match self.route {
            Route::Template(id) => {
                if let Some(template) = self
                    .library
                    .templates
                    .iter_mut()
                    .find(|template| template.id == id)
                {
                    template.layout = edit.layout;
                }
            }
            Route::Carousel(id) => {
                if let Some(carousel) = self
                    .library
                    .carousels
                    .iter_mut()
                    .find(|carousel| carousel.id == id)
                {
                    carousel.layout = edit.layout;
                    carousel.photos = edit
                        .photos
                        .into_iter()
                        .map(|(frame_id, photo)| (frame_id, photo.into_blob()))
                        .collect();
                    carousel.disk = edit.disk;
                }
            }
            Route::Home => return,
        }
        self.set_grid_cells(edit.grid_cells);
        self.reset_transient_selection();
        if self.current_photo_stamp() != before {
            self.library.touch_images();
            self.reload_assets(ctx);
        }
        self.note_geometry();
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(in crate::ui) fn release_history_saved_bytes(&mut self) {
        let Route::Carousel(id) = self.route else {
            return;
        };
        let Some(carousel) = self
            .library
            .carousels
            .iter()
            .find(|carousel| carousel.id == id)
        else {
            return;
        };
        let on_disk: HashMap<u64, std::path::PathBuf> = carousel
            .photos
            .values()
            .filter_map(|blob| match &blob.bytes {
                crate::library::BlobBytes::OnDisk(path) => Some((blob.uid, path.clone())),
                crate::library::BlobBytes::InMemory(_) => None,
            })
            .collect();
        if on_disk.is_empty() {
            return;
        }
        for edit in self.history.iter_mut().chain(self.drag_origin.iter_mut()) {
            for photo in edit.photos.values_mut() {
                if let Some(path) = on_disk.get(&photo.0.uid) {
                    photo.0.bytes = crate::library::BlobBytes::OnDisk(path.clone());
                }
            }
        }
    }

    pub(super) fn reset_transient_selection(&mut self) {
        let selected_ok = self.selected.is_some_and(|id| {
            self.layout()
                .is_some_and(|layout| layout.frame(id).is_some())
        });
        if !selected_ok {
            self.selected = None;
            self.edit_frame = false;
        }
        self.clamp_active_canvas();
        self.drag = None;
        self.bg_pan = None;
        self.drag_origin = None;
        self.crop_session = None;
        self.crop_press = None;
    }

    fn current_photo_stamp(&self) -> Vec<(u64, u64)> {
        let Route::Carousel(id) = self.route else {
            return Vec::new();
        };
        self.library
            .carousels
            .iter()
            .find(|carousel| carousel.id == id)
            .map(|carousel| photo_stamp(&carousel.photos))
            .unwrap_or_default()
    }

    fn step_history(&mut self, ctx: &egui::Context, redo: bool) {
        self.seal_drag();
        let Some(current) = self.capture_edit() else {
            return;
        };
        let target = if redo {
            self.history.take_redo(current)
        } else {
            self.history.take_undo(current)
        };
        let Some(target) = target else {
            return;
        };
        self.dismiss_undo_toasts();
        self.restore_edit(target, ctx);
        self.status = if redo { "Redone" } else { "Undone" }.to_string();
    }

    pub(in crate::ui) fn undo_edit(&mut self, ctx: &egui::Context) {
        self.step_history(ctx, false);
    }

    pub(in crate::ui) fn redo_edit(&mut self, ctx: &egui::Context) {
        self.step_history(ctx, true);
    }
}
