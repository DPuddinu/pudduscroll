mod actions;
mod card;
mod chrome;
mod crop;
mod draw;
mod export_modal;
#[cfg(test)]
mod features;
mod history;
mod home;
mod jobs;
mod modals;
mod photo_library;
mod photo_library_import;
mod rail;
mod session;
mod settings;
mod shell;
mod skeleton;
mod state;
mod strip;
mod strip_paint;
mod theme;
mod toast;
mod toolbar;

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};
use web_time::Instant;

use eframe::egui;
use pudduscroll_core::{AspectRatio, EncodedCanvas, ExportFormat, FrameId};

use crate::library::{Library, SaveRequest};
use crate::settings::{AppSettings, Command, DEFAULT_RAIL_WEIGHTS};

use history::{Edit, EditHistory};

pub(super) use crate::library::{MAX_GRID_CELLS, MIN_GRID_CELLS};
use state::{
    BgPan, Confirm, CropGesture, CropSession, DecodeTarget, Drag, EstimateMsg, EstimateUpdate,
    ExportUpdate, HomeAction, HomeSection, IncomingPhoto, PendingUpload, PhotoAsset, RailTool,
    Route,
};
use theme::{
    ACCENT, BG, CANVAS_BG, COVER_EMPTY, CROP_HANDLE_HIT, DEFAULT_EDITOR_ZOOM, EDITOR_ZOOM_SPEED,
    EXTREME, HAIRLINE, HOME_NAV_W, HOME_STACK_BELOW, INK, MAX_EDITOR_ZOOM, MENU_H, MUTED,
    OUTSIDE_FRAME_ALPHA, PANEL, PLUS_FILL, RAIL_DOCK_BELOW, RAIL_ICON_W, RAIL_PANES, RAIL_SPLIT,
    RAIL_W, SELECT_BG, SKELETON_BONE, TEXT, TOOLBAR_H, UNDO_LIMIT,
};

#[expect(
    clippy::struct_excessive_bools,
    reason = "editor flags stay independent"
)]
pub struct PudduScrollApp {
    library: Library,
    library_ready: bool,
    can_store: bool,
    route: Route,
    home_section: HomeSection,
    assets: HashMap<FrameId, PhotoAsset>,
    cover_textures: HashMap<u64, egui::TextureHandle>,
    selected: Option<FrameId>,
    active_canvas: Option<usize>,
    edit_frame: bool,
    free_rotate: bool,
    frame_rotate: bool,
    settings: AppSettings,
    settings_open: bool,
    rebind: Option<Command>,
    preview_index: usize,
    geometry_revision: u64,
    drag: Option<Drag>,
    bg_pan: Option<BgPan>,
    layer_drag: Option<rail::LayerDragState>,
    gesture: String,
    status: String,
    toaster: toast::Toaster,
    estimate_mb: Option<f64>,
    estimate_for: Option<(u64, u8, ExportFormat)>,
    estimate_canvases: Option<Arc<[EncodedCanvas]>>,
    estimate_after: Option<Instant>,
    estimate_label: String,
    estimate_done: usize,
    estimate_rx: Option<Receiver<EstimateUpdate>>,
    export_rx: Option<Receiver<ExportUpdate>>,
    export_done: usize,
    photo_tx: Sender<IncomingPhoto>,
    photo_rx: Receiver<IncomingPhoto>,
    update_rx: Option<Receiver<crate::update::Event>>,
    update_offer: Option<crate::update::Offer>,
    save_tx: Sender<SaveRequest>,
    pending_uploads: VecDeque<PendingUpload>,
    loading: HashMap<(u64, FrameId), u64>,
    cover_pending: HashMap<u64, u64>,
    load_token: u64,
    painted: u64,
    exporting: bool,
    export_open: bool,
    overwrite_dir: Option<PathBuf>,
    overwrite_names: Vec<String>,
    editor_zoom: f32,
    zoom_basis: (u32, u32),
    strip_pan: egui::Vec2,
    reveal_canvas: Option<usize>,
    strip_wheel_pan: bool,
    center_strip: bool,
    strip_rect: Option<egui::Rect>,
    view_rect: Option<egui::Rect>,
    history: EditHistory<Edit>,
    drag_origin: Option<Edit>,
    crop_session: Option<CropSession>,
    crop_press: Option<egui::Pos2>,
    show_grid: bool,
    snap_to_grid: bool,
    grid_cells: i32,
    rail_tool: RailTool,
    rail_open: bool,
    rail_weights: [f32; RAIL_PANES],
    create_open: bool,
    snapshot_open: bool,
    snapshot_name: String,
    about_open: bool,
    confirm: Option<Confirm>,
    link_open: bool,
    link_url: String,
    sharing: bool,
    importing: bool,
    paste_stamp: Option<u64>,
    paste_mark: Option<(u64, FrameId)>,
    paste_job: Option<(u64, u64, FrameId)>,
    paste_focused: bool,
    paste_look: u64,
    create_name: String,
    create_ratio: AspectRatio,
    name_dirty: bool,
    widgets: Vec<(String, egui::Rect)>,
    plus_rects: Vec<(FrameId, egui::Rect)>,
    library_panel_focus: bool,
    library_selected: HashSet<u64>,
    library_anchor: Option<u64>,
    library_marquee: Option<(egui::Pos2, egui::Pos2)>,
    library_drag_photo: Option<(u64, egui::Pos2)>,
    library_resizing: bool,
    library_textures: HashMap<(u64, u64), egui::TextureHandle>,
    library_thumb_pending: HashSet<(u64, u64)>,
    library_import: Option<photo_library::LibraryImportState>,
}
