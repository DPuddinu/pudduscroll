use std::sync::Arc;

use eframe::egui;
use image::RgbaImage;
use pudduscroll_core::{Crop, CropPreset, EncodedCanvas, ExportFormat, FrameId, Handle};

use crate::host::PickedFile;
use crate::library::{Blob, Carousel, Library};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::ui) enum RailTool {
    Canvas,
    Photo,
    Crop,
    Snapshots,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::ui) enum Route {
    Home,
    Template(u64),
    Carousel(u64),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::ui) enum HomeSection {
    Carousels,
    Templates,
}

#[derive(Clone, Copy)]
pub(in crate::ui) enum HomeAction {
    OpenTemplate(u64),
    EditTemplate(u64),
    DeleteTemplate(u64),
    OpenCarousel(u64),
    DuplicateCarousel(u64),
    DeleteCarousel(u64),
    MakeTemplate(u64),
}

pub(in crate::ui) enum Confirm {
    DeleteCarousel(u64),
    DeleteTemplate(u64),
    RemoveCanvases(Vec<usize>),
    RemoveFrame(FrameId),
    RemovePhoto(FrameId),
    LoadImage(FrameId),
    DeleteSnapshot(u64),
    DeleteLibraryPhotos(Vec<u64>),
}

#[derive(Clone, Copy, PartialEq)]
pub(in crate::ui) enum BgPan {
    Armed(egui::Pos2),
    Active,
}

#[derive(Clone, Copy)]
pub(in crate::ui) enum Drag {
    MoveFrame {
        id: FrameId,
        grab_x: f32,
        grab_y: f32,
    },
    ResizeFrame {
        id: FrameId,
        handle: Handle,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    },
    Pan {
        id: FrameId,
        grab_x: f32,
        grab_y: f32,
    },
    Rotate {
        id: FrameId,
    },
    RotateFrame {
        id: FrameId,
    },
}

impl Drag {
    pub(in crate::ui) fn id(self) -> FrameId {
        match self {
            Drag::MoveFrame { id, .. }
            | Drag::ResizeFrame { id, .. }
            | Drag::Pan { id, .. }
            | Drag::Rotate { id }
            | Drag::RotateFrame { id } => id,
        }
    }
}

pub(in crate::ui) struct CropSession {
    pub(in crate::ui) id: FrameId,
    pub(in crate::ui) preset: CropPreset,
    pub(in crate::ui) crop: Crop,
    pub(in crate::ui) drag: Option<CropGesture>,
}

#[derive(Clone, Copy)]
pub(in crate::ui) enum CropGesture {
    Move { grab_x: f32, grab_y: f32 },
    Resize { handle: Handle, origin: Crop },
}

pub(in crate::ui) struct EstimateMsg {
    pub(in crate::ui) geometry: u64,
    pub(in crate::ui) quality: u8,
    pub(in crate::ui) format: ExportFormat,
    pub(in crate::ui) result: Result<Arc<[EncodedCanvas]>, String>,
}

pub(in crate::ui) enum EstimateUpdate {
    Slide { done: usize, total: usize },
    Ready(EstimateMsg),
}

pub(in crate::ui) enum ExportUpdate {
    Exporting { done: usize, total: usize },
    Saving,
    Finished(Result<String, String>),
}

pub(in crate::ui) struct PhotoAsset {
    pub(in crate::ui) texture: egui::TextureHandle,
    pub(in crate::ui) uid: u64,
}

#[derive(Clone, Copy)]
pub(in crate::ui) enum DecodeTarget {
    Frame { carousel_id: u64, frame_id: FrameId },
    DiskFrame { carousel_id: u64, frame_id: FrameId },
    TrayPhoto { carousel_id: u64, frame_id: FrameId },
}

#[expect(
    clippy::large_enum_variant,
    reason = "carousel import message is sent once per import action"
)]
pub(in crate::ui) enum IncomingPhoto {
    Library(Result<Library, String>),
    Chosen {
        target: DecodeTarget,
        picked: PickedFile,
    },
    Decoded {
        token: u64,
        target: DecodeTarget,
        result: Result<Blob, String>,
    },
    FrameProxy {
        carousel_id: u64,
        frame_id: FrameId,
        token: u64,
        uid: u64,
        name: String,
        result: Result<Arc<RgbaImage>, String>,
    },
    Saved {
        generation: u64,
        result: Result<(), String>,
    },
    Shared(Result<String, String>),
    Imported(Option<Result<Carousel, String>>),
    LibraryThumb {
        carousel_id: u64,
        photo_id: u64,
        image: Result<RgbaImage, String>,
    },
}

pub(in crate::ui) enum PendingUpload {
    Frame {
        carousel_id: u64,
        frame_id: FrameId,
        token: u64,
        uid: u64,
        name: String,
        proxy: Arc<RgbaImage>,
    },
    Cover {
        template_id: u64,
        token: u64,
        proxy: Arc<RgbaImage>,
    },
    LibraryThumb {
        carousel_id: u64,
        photo_id: u64,
        image: RgbaImage,
    },
}
