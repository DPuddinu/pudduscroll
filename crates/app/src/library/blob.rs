use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::Sender;

use image::RgbaImage;

static NEXT_BLOB_UID: AtomicU64 = AtomicU64::new(1);

pub(super) fn next_blob_uid() -> u64 {
    NEXT_BLOB_UID.fetch_add(1, Ordering::Relaxed)
}

pub(super) const COVER_THUMB_EDGE: u32 = 256;

#[derive(Clone)]
pub enum BlobBytes {
    InMemory(Arc<[u8]>),
    OnDisk(PathBuf),
}

#[derive(Clone)]
pub struct Blob {
    pub name: String,
    pub ext: String,
    pub bytes: BlobBytes,
    pub width: u32,
    pub height: u32,
    pub(super) proxy: Option<Arc<RgbaImage>>,
    pub(super) thumb: Arc<RgbaImage>,
    pub source: Option<String>,
    pub(crate) uid: u64,
}

impl Blob {
    pub(crate) fn read_bytes(&self) -> Result<Arc<[u8]>, String> {
        match &self.bytes {
            BlobBytes::InMemory(bytes) => Ok(Arc::clone(bytes)),
            BlobBytes::OnDisk(path) => crate::disk::read(path)
                .map(Arc::from)
                .map_err(|error| format!("Could not read {}: {error}", path.display())),
        }
    }

    pub(crate) fn image_source(&self) -> ImageSource {
        match &self.bytes {
            BlobBytes::InMemory(bytes) => ImageSource::Memory(Arc::clone(bytes)),
            BlobBytes::OnDisk(path) => ImageSource::Disk(path.clone()),
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn set_on_disk(&mut self, path: PathBuf) {
        self.bytes = BlobBytes::OnDisk(path);
    }

    pub(crate) fn detach_from_disk(&mut self) -> Result<(), String> {
        if let BlobBytes::OnDisk(path) = &self.bytes {
            let bytes = crate::disk::read(path)
                .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
            self.bytes = BlobBytes::InMemory(Arc::from(bytes));
        }
        Ok(())
    }

    pub(crate) fn screen(&self) -> Arc<RgbaImage> {
        self.proxy
            .as_ref()
            .map_or_else(|| Arc::clone(&self.thumb), Arc::clone)
    }

    pub(crate) fn proxy(&self) -> Option<Arc<RgbaImage>> {
        self.proxy.as_ref().map(Arc::clone)
    }

    pub(crate) fn thumb(&self) -> Arc<RgbaImage> {
        Arc::clone(&self.thumb)
    }

    pub(crate) fn release_proxy(&mut self) {
        self.proxy = None;
    }

    pub(crate) fn without_proxy(&self) -> Self {
        Self {
            name: self.name.clone(),
            ext: self.ext.clone(),
            bytes: self.bytes.clone(),
            width: self.width,
            height: self.height,
            proxy: None,
            thumb: Arc::clone(&self.thumb),
            source: self.source.clone(),
            uid: self.uid,
        }
    }
}

#[derive(Clone, Debug)]
pub enum ImageSource {
    Memory(Arc<[u8]>),
    Disk(PathBuf),
}

#[derive(Clone, Debug)]
pub struct SnapshotImage {
    pub name: String,
    pub source: ImageSource,
}

#[derive(Clone, Debug)]
pub struct LibrarySnapshot {
    pub generation: u64,
    pub text: String,
    pub images: Option<Vec<SnapshotImage>>,
    pub keep: HashSet<String>,
}

pub struct SaveRequest {
    pub snapshot: LibrarySnapshot,
    pub ack: Option<Sender<Result<(), String>>>,
}
