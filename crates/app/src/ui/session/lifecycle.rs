use eframe::egui;
use pudduscroll_core::FrameId;

use crate::ui::{
    Confirm, DEFAULT_EDITOR_ZOOM, HomeSection, PendingUpload, PudduScrollApp, RailTool, Route,
};

impl PudduScrollApp {
    pub(in crate::ui) fn removable_canvases(&self) -> Option<Vec<usize>> {
        let layout = self.layout()?;
        let active = self.active_canvas?;
        (layout.canvas_count > 1 && active < layout.canvas_count).then_some(vec![active])
    }

    pub(in crate::ui) fn delete_selection(&mut self) {
        if self.library_panel_focus && !self.library_selected.is_empty() {
            self.prompt_delete_library_photos();
            return;
        }
        if let Some(id) = self.selected {
            let has_photo = self
                .layout()
                .and_then(|layout| layout.frame(id))
                .is_some_and(|frame| frame.photo.is_some());
            self.confirm = Some(if has_photo {
                Confirm::RemovePhoto(id)
            } else {
                Confirm::RemoveFrame(id)
            });
            return;
        }
        if let Some(chosen) = self.removable_canvases() {
            self.confirm = Some(Confirm::RemoveCanvases(chosen));
        }
    }

    pub(in crate::ui) fn remove_photo(&mut self, id: FrameId) {
        self.checkpoint();
        self.forget_load(id);
        if let Route::Carousel(carousel_id) = self.route {
            self.library.clear_photo(carousel_id, id);
        }
        self.assets.remove(&id);
        if self
            .crop_session
            .as_ref()
            .is_some_and(|session| session.id == id)
        {
            self.crop_session = None;
        }
        self.drag = None;
        self.free_rotate = false;
        self.frame_rotate = false;
        self.status = "Photo removed".to_string();
        self.toast_undo("Photo deleted");
        self.note_geometry();
    }

    pub(in crate::ui) fn release_frame(&mut self, id: FrameId) {
        self.forget_load(id);
        if let Route::Carousel(carousel_id) = self.route {
            self.library.clear_photo(carousel_id, id);
        }
        self.assets.remove(&id);
        if self.selected == Some(id) {
            self.selected = None;
            self.edit_frame = false;
        }
        if self
            .crop_session
            .as_ref()
            .is_some_and(|session| session.id == id)
        {
            self.crop_session = None;
        }
        if self.drag.is_some_and(|drag| drag.id() == id) {
            self.drag = None;
        }
    }

    pub(in crate::ui) fn remove_canvases(&mut self, indices: &[usize]) {
        self.checkpoint();
        let shift = indices
            .iter()
            .filter(|index| **index < self.preview_index)
            .count();
        let Some(removed) = self
            .layout_mut()
            .and_then(|layout| layout.remove_canvases(indices))
        else {
            return;
        };
        for id in removed {
            self.release_frame(id);
        }
        self.active_canvas = None;
        self.preview_index = self.preview_index.saturating_sub(shift);
        self.toast_undo(if indices.len() == 1 {
            "Canvas deleted"
        } else {
            "Canvases deleted"
        });
        self.note_geometry();
    }

    pub(super) fn clamp_active_canvas(&mut self) {
        let Some(index) = self.active_canvas else {
            return;
        };
        let count = self.layout().map_or(0, |layout| layout.canvas_count);
        if index >= count {
            self.active_canvas = None;
        }
    }

    pub(in crate::ui) fn remove_frame(&mut self, id: FrameId) {
        self.checkpoint();
        self.release_frame(id);
        if let Some(layout) = self.layout_mut() {
            layout.remove_frame(id);
        }
        self.drag = None;
        self.edit_frame = false;
        self.status = "Frame removed".to_string();
        self.toast_undo("Frame deleted");
        self.note_geometry();
    }

    pub(in crate::ui) fn enter(&mut self, route: Route, ctx: &egui::Context) {
        if let Route::Carousel(id) = route {
            self.library.touch_carousel(id);
            self.home_section = HomeSection::Carousels;
        }
        if let Route::Template(_) = route {
            self.home_section = HomeSection::Templates;
        }
        self.route = route;
        self.selected = None;
        self.active_canvas = None;
        self.edit_frame = false;
        self.free_rotate = false;
        self.frame_rotate = false;
        self.drag = None;
        self.bg_pan = None;
        self.gesture = "none".to_string();
        self.crop_session = None;
        self.crop_press = None;
        self.preview_index = 0;
        self.editor_zoom = DEFAULT_EDITOR_ZOOM;
        self.strip_pan = egui::Vec2::ZERO;
        self.reveal_canvas = None;
        self.strip_wheel_pan = false;
        self.center_strip = true;
        self.strip_rect = None;
        self.view_rect = None;
        self.history.clear();
        self.dismiss_undo_toasts();
        self.drag_origin = None;
        self.close_export_modal();
        self.cancel_overwrite();
        self.create_open = false;
        self.snapshot_open = false;
        self.rail_tool = RailTool::Canvas;
        self.confirm = None;
        self.link_open = false;
        self.show_grid = true;
        self.snap_to_grid = true;
        self.plus_rects.clear();
        if let Some(layout) = self.layout() {
            self.zoom_basis = (layout.ratio.width, layout.ratio.height);
        }
        self.reload_assets(ctx);
    }

    pub(in crate::ui) fn open_snapshot_modal(&mut self) {
        self.snapshot_name = crate::ui::history::default_snapshot_name();
        self.snapshot_open = true;
    }

    pub(in crate::ui) fn create_named_snapshot(&mut self) {
        let Route::Carousel(id) = self.route else {
            return;
        };
        let name = self.snapshot_name.trim().to_string();
        if name.is_empty() {
            return;
        }
        if self.library.create_snapshot(id, &name).is_some() {
            self.snapshot_open = false;
            self.status = "Snapshot created".to_string();
            self.persist();
        }
    }

    pub(in crate::ui) fn apply_named_snapshot(&mut self, snapshot_id: u64, ctx: &egui::Context) {
        let Route::Carousel(id) = self.route else {
            return;
        };
        self.checkpoint();
        if !self.library.apply_snapshot(id, snapshot_id) {
            return;
        }
        if let Some(cells) = self
            .library
            .carousels
            .iter()
            .find(|carousel| carousel.id == id)
            .map(|carousel| carousel.grid_cells)
        {
            self.set_grid_cells(cells);
        }
        self.reset_transient_selection();
        self.reload_assets(ctx);
        self.note_geometry();
        self.status = "Snapshot applied".to_string();
        self.persist();
    }

    pub(in crate::ui) fn delete_named_snapshot(&mut self, snapshot_id: u64) {
        let Route::Carousel(id) = self.route else {
            return;
        };
        if self.library.delete_snapshot(id, snapshot_id) {
            self.status = "Snapshot deleted".to_string();
            self.persist();
        }
    }

    pub(in crate::ui) fn go_home(&mut self) {
        let open = match self.route {
            Route::Carousel(id) => Some(id),
            _ => None,
        };
        self.refresh_open_carousel_cover();
        if let Some(id) = open {
            self.library.touch_carousel(id);
            self.library.clear_photos(id);
            self.home_section = HomeSection::Carousels;
        }
        self.library.visuals = self.library.visuals.wrapping_add(1);
        self.persist();
        self.dismiss_undo_toasts();
        self.status.clear();
        self.route = Route::Home;
        self.drag = None;
        self.crop_session = None;
        self.crop_press = None;
        self.selected = None;
        self.active_canvas = None;
        self.edit_frame = false;
        self.free_rotate = false;
        self.frame_rotate = false;
        self.close_export_modal();
        self.cancel_overwrite();
        self.confirm = None;
        self.link_open = false;
        self.assets.clear();
        self.loading.clear();
        self.library_textures.clear();
        self.library_thumb_pending.clear();
        self.pending_uploads.retain(|pending| {
            !matches!(
                pending,
                PendingUpload::Frame { .. } | PendingUpload::LibraryThumb { .. }
            )
        });
        self.plus_rects.clear();
    }
}
