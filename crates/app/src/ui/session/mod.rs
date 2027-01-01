mod edit_history;
mod input;
mod lifecycle;
mod saver;

use std::collections::{HashMap, VecDeque};
use std::sync::mpsc;

use eframe::egui;
use pudduscroll_core::{AspectRatio, Layout};

use crate::library::{DEFAULT_GRID_CELLS, Library, SaveRequest, clamp_grid_cells};
use crate::ui::draw::apply_style;
use crate::ui::history::EditHistory;
use crate::ui::{
    DEFAULT_EDITOR_ZOOM, HomeSection, IncomingPhoto, PudduScrollApp, RailTool, Route, UNDO_LIMIT,
};

#[cfg(target_arch = "wasm32")]
pub(super) use saver::drive_saver;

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

    pub(in crate::ui) fn assemble(ctx: &egui::Context) -> Self {
        apply_style(ctx);
        let (photo_tx, photo_rx) = mpsc::channel();
        let save_tx = saver::spawn_saver(photo_tx.clone());
        let settings = crate::settings::AppSettings::load();
        let rail_weights = settings.rail;
        Self {
            library: Library::empty(),
            library_ready: false,
            can_store: false,
            route: Route::Home,
            home_section: HomeSection::Carousels,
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
            geometry_revision: 0,
            drag: None,
            bg_pan: None,
            layer_drag: None,
            gesture: "none".to_string(),
            status: String::new(),
            toaster: crate::ui::toast::Toaster::default(),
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

    pub(in crate::ui) fn layout(&self) -> Option<&Layout> {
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

    pub(in crate::ui) fn layout_mut(&mut self) -> Option<&mut Layout> {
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

    pub(in crate::ui) fn metrics(&self) -> Option<(f32, usize)> {
        self.layout()
            .map(|layout| (layout.ratio.value(), layout.canvas_count))
    }

    pub(in crate::ui) fn grid_cells(&self) -> i32 {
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

    pub(in crate::ui) fn set_grid_cells(&mut self, cells: i32) {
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

    pub(in crate::ui) fn item_name(&self) -> String {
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

    pub(in crate::ui) fn has_photo(&self) -> bool {
        self.layout()
            .is_some_and(|layout| layout.frames.iter().any(|frame| frame.photo.is_some()))
    }

    pub(in crate::ui) fn remember(&mut self, name: impl Into<String>, rect: egui::Rect) {
        self.widgets.push((name.into(), rect));
    }

    pub(in crate::ui) fn persist(&mut self) {
        if !self.can_store {
            return;
        }
        let snapshot = self.library.snapshot();
        let _ = self.save_tx.send(SaveRequest {
            snapshot,
            ack: None,
        });
    }

    pub(in crate::ui) fn flush_store(&mut self) {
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
            saver::drive_saver();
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

    pub(in crate::ui) fn note_geometry(&mut self) {
        self.geometry_revision = self.geometry_revision.wrapping_add(1);
        self.library.visuals = self.library.visuals.wrapping_add(1);
        self.estimate_canvases = None;
        self.estimate_for = None;
        if self.export_open {
            self.schedule_estimate();
        }
        self.persist();
    }
}
