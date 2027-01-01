use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::sync::mpsc::{self, Sender};

use eframe::egui;
use pudduscroll_core::{AspectRatio, FrameId, Layout};
use web_time::Instant;

use crate::library::{
    DEFAULT_GRID_CELLS, Library, SaveRequest, clamp_grid_cells, library_directory, write_snapshot,
};

use super::draw::apply_style;
use super::history::{Edit, EditHistory, HISTORY_WINDOW, HistoryKind, photo_stamp};
use super::{
    Confirm, DEFAULT_EDITOR_ZOOM, IncomingPhoto, PendingUpload, PudduScrollApp, RailTool, Route,
    UNDO_LIMIT,
};

impl PudduScrollApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let app = Self::assemble(&cc.egui_ctx);
        let load_tx = app.photo_tx.clone();
        let ctx = cc.egui_ctx.clone();
        crate::host::boot(move || {
            let _ = load_tx.send(IncomingPhoto::Library(Library::load()));
            ctx.request_repaint();
        });
        app
    }

    pub(super) fn assemble(ctx: &egui::Context) -> Self {
        apply_style(ctx);
        let (photo_tx, photo_rx) = mpsc::channel();
        let save_tx = spawn_saver(photo_tx.clone());
        let settings = crate::settings::AppSettings::load();
        let rail_weights = settings.rail;
        Self {
            library: Library::empty(),
            library_ready: false,
            can_store: false,
            route: Route::Home,
            home_section: super::HomeSection::Carousels,
            assets: HashMap::new(),
            cover_textures: HashMap::new(),
            selected: None,
            active_canvas: None,
            edit_frame: false,
            free_rotate: false,
            frame_rotate: false,
            settings,
            settings_open: false,
            rebind: None,
            preview_index: 0,
            preview_texture: None,
            preview_key: None,
            preview_job: None,
            geometry_revision: 0,
            drag: None,
            layer_drag: None,
            gesture: "none".to_string(),
            status: String::new(),
            toaster: super::toast::Toaster::default(),
            estimate_mb: None,
            estimate_for: None,
            estimate_canvases: None,
            estimate_after: None,
            estimate_label: String::new(),
            estimate_done: 0,
            estimate_rx: None,
            export_rx: None,
            export_done: 0,
            photo_tx,
            photo_rx,
            update_rx: crate::update::start(),
            update_offer: None,
            save_tx,
            pending_uploads: VecDeque::new(),
            loading: HashMap::new(),
            cover_pending: HashMap::new(),
            load_token: 0,
            painted: 0,
            exporting: false,
            export_open: false,
            overwrite_dir: None,
            overwrite_names: Vec::new(),
            editor_zoom: DEFAULT_EDITOR_ZOOM,
            zoom_basis: (4, 5),
            strip_pan: egui::Vec2::ZERO,
            reveal_canvas: None,
            strip_wheel_pan: false,
            center_strip: true,
            strip_rect: None,
            view_rect: None,
            history: EditHistory::new(UNDO_LIMIT),
            drag_origin: None,
            crop_session: None,
            crop_press: None,
            show_grid: true,
            snap_to_grid: true,
            grid_cells: DEFAULT_GRID_CELLS,
            rail_tool: RailTool::Canvas,
            rail_open: false,
            rail_weights,
            create_open: false,
            snapshot_open: false,
            snapshot_name: String::new(),
            about_open: false,
            confirm: None,
            link_open: false,
            link_url: String::new(),
            sharing: false,
            importing: false,
            paste_stamp: None,
            paste_mark: None,
            paste_job: None,
            paste_focused: false,
            paste_look: 0,
            create_name: "Template".to_string(),
            create_ratio: AspectRatio::FOUR_FIVE,
            name_dirty: false,
            widgets: Vec::new(),
            plus_rects: Vec::new(),
            library_panel_focus: false,
            library_selected: std::collections::HashSet::new(),
            library_anchor: None,
            library_marquee: None,
            library_drag_photo: None,
            library_resizing: false,
            library_textures: HashMap::new(),
            library_thumb_pending: std::collections::HashSet::new(),
            library_import: None,
        }
    }

    pub(super) fn layout(&self) -> Option<&Layout> {
        match self.route {
            Route::Home => None,
            Route::Template(id) => self
                .library
                .templates
                .iter()
                .find(|template| template.id == id)
                .map(|template| &template.layout),
            Route::Carousel(id) => self
                .library
                .carousels
                .iter()
                .find(|carousel| carousel.id == id)
                .map(|carousel| &carousel.layout),
        }
    }

    pub(super) fn layout_mut(&mut self) -> Option<&mut Layout> {
        match self.route {
            Route::Home => None,
            Route::Template(id) => self
                .library
                .templates
                .iter_mut()
                .find(|template| template.id == id)
                .map(|template| &mut template.layout),
            Route::Carousel(id) => self
                .library
                .carousels
                .iter_mut()
                .find(|carousel| carousel.id == id)
                .map(|carousel| &mut carousel.layout),
        }
    }

    pub(super) fn metrics(&self) -> Option<(f32, usize)> {
        self.layout()
            .map(|layout| (layout.ratio.value(), layout.canvas_count))
    }

    pub(super) fn grid_cells(&self) -> i32 {
        let cells = match self.route {
            Route::Carousel(id) => self
                .library
                .carousels
                .iter()
                .find(|carousel| carousel.id == id)
                .map_or(self.grid_cells, |carousel| carousel.grid_cells),
            Route::Home | Route::Template(_) => self.grid_cells,
        };
        clamp_grid_cells(cells)
    }

    pub(super) fn set_grid_cells(&mut self, cells: i32) {
        let cells = clamp_grid_cells(cells);
        if let Route::Carousel(id) = self.route
            && let Some(carousel) = self
                .library
                .carousels
                .iter_mut()
                .find(|carousel| carousel.id == id)
        {
            carousel.grid_cells = cells;
            return;
        }
        self.grid_cells = cells;
    }

    pub(super) fn item_name(&self) -> String {
        match self.route {
            Route::Home => String::new(),
            Route::Template(id) => self
                .library
                .templates
                .iter()
                .find(|template| template.id == id)
                .map(|template| template.name.clone())
                .unwrap_or_default(),
            Route::Carousel(id) => self
                .library
                .carousels
                .iter()
                .find(|carousel| carousel.id == id)
                .map(|carousel| carousel.name.clone())
                .unwrap_or_default(),
        }
    }

    pub(super) fn has_photo(&self) -> bool {
        self.layout()
            .is_some_and(|layout| layout.frames.iter().any(|frame| frame.photo.is_some()))
    }

    pub(super) fn remember(&mut self, name: impl Into<String>, rect: egui::Rect) {
        self.widgets.push((name.into(), rect));
    }

    pub(super) fn persist(&mut self) {
        if !self.can_store {
            return;
        }
        let snapshot = self.library.snapshot();
        let _ = self.save_tx.send(SaveRequest {
            snapshot,
            ack: None,
        });
    }

    pub(super) fn flush_store(&mut self) {
        if !self.can_store {
            return;
        }
        let snapshot = self.library.snapshot();
        #[cfg(target_arch = "wasm32")]
        {
            let _ = self.save_tx.send(SaveRequest {
                snapshot,
                ack: None,
            });
            drive_saver();
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let (tx, rx) = mpsc::channel();
            if self
                .save_tx
                .send(SaveRequest {
                    snapshot,
                    ack: Some(tx),
                })
                .is_ok()
                && let Ok(Err(error)) = rx.recv()
            {
                self.toast(error);
            }
        }
    }

    pub(super) fn note_geometry(&mut self) {
        self.geometry_revision = self.geometry_revision.wrapping_add(1);
        self.library.visuals = self.library.visuals.wrapping_add(1);
        self.estimate_canvases = None;
        self.estimate_for = None;
        if self.export_open {
            self.schedule_estimate();
        }
        self.persist();
    }

    pub(super) fn checkpoint(&mut self) {
        self.seal_drag();
        let Some(edit) = self.capture_edit() else {
            return;
        };
        self.history.checkpoint(edit);
        self.dismiss_undo_toasts();
    }

    pub(super) fn edit_coalesced(&mut self, kind: HistoryKind) {
        let now = Instant::now();
        if self.history.absorb(kind, now, HISTORY_WINDOW) {
            return;
        }
        self.checkpoint();
        self.history.arm(kind, now);
    }

    pub(super) fn edit_grid(&mut self, previous: i32, updated: i32) {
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

    pub(super) fn begin_history_drag(&mut self) {
        self.seal_drag();
        self.drag_origin = self.capture_edit();
    }

    pub(super) fn seal_drag(&mut self) {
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

    pub(super) fn zoom_origin(&mut self) -> Option<Edit> {
        let now = Instant::now();
        if self.history.absorb(HistoryKind::Zoom, now, HISTORY_WINDOW) {
            None
        } else {
            self.seal_drag();
            self.capture_edit()
        }
    }

    pub(super) fn remember_zoom(&mut self, before: Option<Edit>) {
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
                        .map(|(frame_id, blob)| {
                            (*frame_id, super::history::HistoryPhoto::from_blob(blob))
                        })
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
    pub(super) fn release_history_saved_bytes(&mut self) {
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

    fn reset_transient_selection(&mut self) {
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

    pub(super) fn undo_edit(&mut self, ctx: &egui::Context) {
        self.step_history(ctx, false);
    }

    pub(super) fn redo_edit(&mut self, ctx: &egui::Context) {
        self.step_history(ctx, true);
    }
}

impl PudduScrollApp {
    pub(super) fn handle_keys(&mut self, ctx: &egui::Context) {
        if self.capture_rebind(ctx) || self.overwrite_dir.is_some() || self.confirm.is_some() {
            return;
        }
        if self.handle_crop_keys(ctx) {
            return;
        }
        let (paste_hit, pasted) =
            ctx.input_mut(|input| take_paste(input, self.paste_stamp.is_some()));
        if self.can_paste_frame(ctx) && paste_hit {
            self.paste_hit(ctx, pasted);
            return;
        }
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let ran = self.dispatch_shortcuts(ctx);
        if !ran && self.export_open {
            self.step_export_preview_keys(ctx);
        }
    }

    fn handle_crop_keys(&mut self, ctx: &egui::Context) -> bool {
        if self.crop_session.is_none() || self.export_open {
            return false;
        }
        let (enter, escape) = ctx.input_mut(|input| {
            (
                input.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
                input.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
            )
        });
        if enter {
            self.commit_crop_session();
            return true;
        }
        if escape {
            self.crop_session = None;
            self.status = "Crop canceled".to_string();
            return true;
        }
        false
    }

    fn can_paste_frame(&self, ctx: &egui::Context) -> bool {
        matches!(self.route, Route::Carousel(_))
            && self.selected.is_some()
            && self.crop_session.is_none()
            && !self.export_open
            && !self.link_open
            && !self.create_open
            && !self.settings_open
            && !ctx.text_edit_focused()
    }

    fn step_export_preview_keys(&mut self, ctx: &egui::Context) {
        let Some((_, count)) = self.metrics() else {
            return;
        };
        if ctx.input(|input| input.key_pressed(egui::Key::ArrowLeft)) && self.preview_index > 0 {
            self.preview_index -= 1;
        }
        if ctx.input(|input| input.key_pressed(egui::Key::ArrowRight))
            && self.preview_index + 1 < count
        {
            self.preview_index += 1;
        }
    }

    pub(super) fn removable_canvases(&self) -> Option<Vec<usize>> {
        let layout = self.layout()?;
        let active = self.active_canvas?;
        (layout.canvas_count > 1 && active < layout.canvas_count).then_some(vec![active])
    }

    pub(super) fn delete_selection(&mut self) {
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

    pub(super) fn remove_photo(&mut self, id: FrameId) {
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

    pub(super) fn release_frame(&mut self, id: FrameId) {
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

    pub(super) fn remove_canvases(&mut self, indices: &[usize]) {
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

    fn clamp_active_canvas(&mut self) {
        let Some(index) = self.active_canvas else {
            return;
        };
        let count = self.layout().map_or(0, |layout| layout.canvas_count);
        if index >= count {
            self.active_canvas = None;
        }
    }

    pub(super) fn remove_frame(&mut self, id: FrameId) {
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

    pub(super) fn enter(&mut self, route: Route, ctx: &egui::Context) {
        if let Route::Carousel(id) = route {
            self.library.touch_carousel(id);
            self.home_section = super::HomeSection::Carousels;
        }
        if let Route::Template(_) = route {
            self.home_section = super::HomeSection::Templates;
        }
        self.route = route;
        self.selected = None;
        self.active_canvas = None;
        self.edit_frame = false;
        self.free_rotate = false;
        self.frame_rotate = false;
        self.drag = None;
        self.gesture = "none".to_string();
        self.crop_session = None;
        self.crop_press = None;
        self.preview_index = 0;
        self.preview_texture = None;
        self.preview_key = None;
        self.preview_job = None;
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

    pub(super) fn open_snapshot_modal(&mut self) {
        self.snapshot_name = super::history::default_snapshot_name();
        self.snapshot_open = true;
    }

    pub(super) fn create_named_snapshot(&mut self) {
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

    pub(super) fn apply_named_snapshot(&mut self, snapshot_id: u64, ctx: &egui::Context) {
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

    pub(super) fn delete_named_snapshot(&mut self, snapshot_id: u64) {
        let Route::Carousel(id) = self.route else {
            return;
        };
        if self.library.delete_snapshot(id, snapshot_id) {
            self.status = "Snapshot deleted".to_string();
            self.persist();
        }
    }

    pub(super) fn go_home(&mut self) {
        let open = match self.route {
            Route::Carousel(id) => Some(id),
            _ => None,
        };
        self.refresh_open_carousel_cover();
        if let Some(id) = open {
            self.library.touch_carousel(id);
            self.library.clear_photos(id);
            self.home_section = super::HomeSection::Carousels;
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
        self.preview_job = None;
        self.pending_uploads.retain(|pending| {
            !matches!(
                pending,
                PendingUpload::Frame { .. }
                    | PendingUpload::Phone { .. }
                    | PendingUpload::LibraryThumb { .. }
            )
        });
        self.plus_rects.clear();
    }
}

#[cfg(test)]
fn take_frame_paste(input: &mut egui::InputState, has_image: bool) -> bool {
    take_paste(input, has_image).0
}

fn take_paste(
    input: &mut egui::InputState,
    has_image: bool,
) -> (bool, Option<Arc<egui::ColorImage>>) {
    let mut found = false;
    let mut image = None;
    input.events.retain(|event| {
        let hit = match event {
            egui::Event::PasteImage(pasted) => {
                image = Some(Arc::clone(pasted));
                true
            }
            egui::Event::Paste(_) => has_image,
            egui::Event::Key {
                key: egui::Key::V,
                modifiers,
                pressed: true,
                ..
            } => modifiers.matches_logically(egui::Modifiers::COMMAND),
            _ => false,
        };
        found |= hit;
        !hit
    });
    (found, image)
}

#[cfg(target_arch = "wasm32")]
struct SaveInbox {
    rx: mpsc::Receiver<SaveRequest>,
    photo_tx: Sender<IncomingPhoto>,
}

#[cfg(target_arch = "wasm32")]
static SAVE_INBOX: std::sync::Mutex<Option<SaveInbox>> = std::sync::Mutex::new(None);

fn spawn_saver(photo_tx: Sender<IncomingPhoto>) -> Sender<SaveRequest> {
    let (tx, rx) = mpsc::channel::<SaveRequest>();
    start_saver(rx, photo_tx);
    tx
}

#[cfg(not(target_arch = "wasm32"))]
fn start_saver(rx: mpsc::Receiver<SaveRequest>, photo_tx: Sender<IncomingPhoto>) {
    std::thread::spawn(move || {
        while let Ok(request) = rx.recv() {
            deliver_save(request, &photo_tx);
        }
    });
}

#[cfg(target_arch = "wasm32")]
fn start_saver(rx: mpsc::Receiver<SaveRequest>, photo_tx: Sender<IncomingPhoto>) {
    *SAVE_INBOX
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(SaveInbox { rx, photo_tx });
}

fn deliver_save(request: SaveRequest, photo_tx: &Sender<IncomingPhoto>) {
    let generation = request.snapshot.generation;
    let had_images = request.snapshot.images.is_some();
    let root = library_directory();
    let result = write_snapshot(&root, &request.snapshot);
    if had_images {
        let _ = photo_tx.send(IncomingPhoto::Saved {
            generation,
            result: result.clone(),
        });
    }
    if let Some(ack) = request.ack {
        let _ = ack.send(result);
    }
}

#[cfg(target_arch = "wasm32")]
pub(super) fn drive_saver() {
    let (pending, photo_tx) = {
        let mut inbox = SAVE_INBOX
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(saver) = inbox.as_mut() else {
            return;
        };
        let mut pending = Vec::new();
        while let Ok(request) = saver.rx.try_recv() {
            pending.push(request);
        }
        (pending, saver.photo_tx.clone())
    };
    for request in pending {
        deliver_save(request, &photo_tx);
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui;

    use super::take_frame_paste;

    fn image_paste() -> egui::Event {
        egui::Event::PasteImage(std::sync::Arc::new(egui::ColorImage::filled(
            [1, 1],
            egui::Color32::WHITE,
        )))
    }

    #[test]
    fn copied_image_paste_is_taken_without_a_v_key() {
        let mut input = egui::InputState::default();
        input.events.push(image_paste());
        assert!(take_frame_paste(&mut input, false));
        assert_eq!(input.events.len(), 0);
    }

    #[test]
    fn copied_image_with_a_url_is_taken() {
        let mut input = egui::InputState::default();
        input
            .events
            .push(egui::Event::Paste("https://example.com/a.jpg".into()));
        assert!(take_frame_paste(&mut input, true));
        assert_eq!(input.events.len(), 0);
    }

    #[test]
    fn text_paste_without_an_image_is_left_alone() {
        let mut input = egui::InputState::default();
        input.events.push(egui::Event::Paste("hello".into()));
        assert!(!take_frame_paste(&mut input, false));
        assert_eq!(input.events.len(), 1);
    }
}
