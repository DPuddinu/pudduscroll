use std::collections::HashMap;

use pudduscroll_core::{FrameId, Layout};

use super::Blob;

#[derive(Clone, Copy)]
pub(super) struct DiskScope {
    pub(super) carousel_id: u64,
    pub(super) snapshot_id: Option<u64>,
}

impl DiskScope {
    pub(super) fn carousel(carousel_id: u64) -> Self {
        Self {
            carousel_id,
            snapshot_id: None,
        }
    }

    pub(super) fn snapshot(carousel_id: u64, snapshot_id: u64) -> Self {
        Self {
            carousel_id,
            snapshot_id: Some(snapshot_id),
        }
    }

    pub(super) fn photo_file(self, frame_id: FrameId, ext: &str) -> String {
        match self.snapshot_id {
            Some(snapshot_id) => {
                format!("c{}-s{snapshot_id}-f{}.{ext}", self.carousel_id, frame_id.0)
            }
            None => format!("c{}-f{}.{ext}", self.carousel_id, frame_id.0),
        }
    }

    pub(super) fn cover_file(self, ext: &str) -> String {
        match self.snapshot_id {
            Some(snapshot_id) => format!("c{}-s{snapshot_id}-cover.{ext}", self.carousel_id),
            None => format!("c{}-cover.{ext}", self.carousel_id),
        }
    }

    pub(super) fn library_file(self, photo_id: u64, ext: &str) -> String {
        format!("c{}-lib{photo_id}.{ext}", self.carousel_id)
    }
}

#[derive(Clone)]
pub struct LibraryPhoto {
    pub id: u64,
    pub name: String,
    pub ext: String,
    pub width: u32,
    pub height: u32,
    pub source: Option<String>,
}

pub struct NewLibraryPhoto {
    pub name: String,
    pub ext: String,
    pub width: u32,
    pub height: u32,
    pub source: Option<String>,
}

pub struct Template {
    pub id: u64,
    pub name: String,
    pub cover: Blob,
    pub layout: Layout,
}

#[derive(Clone)]
pub struct PhotoDisk {
    pub ext: String,
    pub source: Option<String>,
    pub file: Option<String>,
}

impl PhotoDisk {
    pub(super) fn file_name(&self, scope: DiskScope, frame_id: FrameId) -> String {
        self.file
            .clone()
            .unwrap_or_else(|| scope.photo_file(frame_id, &self.ext))
    }
}

#[derive(Clone)]
pub struct Snapshot {
    pub id: u64,
    pub name: String,
    pub layout: Layout,
    pub photos: HashMap<FrameId, Blob>,
    pub disk: HashMap<FrameId, PhotoDisk>,
    pub cover: Option<Blob>,
    pub grid_cells: i32,
}

pub struct Carousel {
    pub id: u64,
    pub name: String,
    pub layout: Layout,
    pub photos: HashMap<FrameId, Blob>,
    pub disk: HashMap<FrameId, PhotoDisk>,
    pub cover: Option<Blob>,
    pub grid_cells: i32,
    pub snapshots: Vec<Snapshot>,
    pub library_photos: Vec<LibraryPhoto>,
    pub next_photo_id: u64,
}
