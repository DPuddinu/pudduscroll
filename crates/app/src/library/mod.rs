mod codec;
mod codec_text;
mod package;
mod storage;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::Sender;

use image::RgbaImage;
use pudduscroll_core::{AspectRatio, CANVAS_GRID, FrameId, Layout};

#[cfg(not(target_arch = "wasm32"))]
pub(crate) use package::download_image;
#[cfg(any(test, target_arch = "wasm32"))]
pub(crate) use package::pasted_image;
pub(crate) use package::{
    blank_template_cover, blob_from_cover_image, carousel_package, clipboard_has_image,
    clipboard_image, clipboard_image_stamp, direct_image_url, linked_image, load_frame_photo,
    read_carousel_package,
};
pub(crate) use storage::{
    blob_from_bytes, decode_display_proxy, import_staging_path, load_blob_in_memory,
    load_library_blob, load_library_photo, make_library_thumbnail,
};
use storage::{
    copy_scope_files, image_files, placeholder_blob, referenced_image_names, template_cover_file,
};
pub use storage::{library_directory, load_blob, write_snapshot};

pub(crate) const MIN_GRID_CELLS: i32 = 2;
pub(crate) const MAX_GRID_CELLS: i32 = 16;
pub(crate) const DEFAULT_GRID_CELLS: i32 = CANVAS_GRID as i32;
pub(crate) const MAX_LINK_BYTES: u64 = 32 * 1024 * 1024;

pub(crate) fn clamp_grid_cells(cells: i32) -> i32 {
    cells.clamp(MIN_GRID_CELLS, MAX_GRID_CELLS)
}

fn fresh_carousel_name(carousels: &[Carousel]) -> String {
    let taken = |name: &str| carousels.iter().any(|carousel| carousel.name == name);
    if !taken("Carousel") {
        return "Carousel".to_string();
    }
    for index in 2..10_000 {
        let name = format!("Carousel {index}");
        if !taken(&name) {
            return name;
        }
    }
    format!("Carousel {}", carousels.len() + 1)
}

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

static NEXT_BLOB_UID: AtomicU64 = AtomicU64::new(1);

fn next_blob_uid() -> u64 {
    NEXT_BLOB_UID.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone)]
pub enum BlobBytes {
    InMemory(Arc<[u8]>),
    OnDisk(PathBuf),
}

const COVER_THUMB_EDGE: u32 = 256;

#[derive(Clone)]
pub struct Blob {
    pub name: String,
    pub ext: String,
    pub bytes: BlobBytes,
    pub width: u32,
    pub height: u32,
    proxy: Option<Arc<RgbaImage>>,
    thumb: Arc<RgbaImage>,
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

    fn set_on_disk(&mut self, path: PathBuf) {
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

pub struct Library {
    pub templates: Vec<Template>,
    pub carousels: Vec<Carousel>,
    pub visuals: u64,
    pub(super) next_id: u64,
    images_dirty: bool,
    image_generation: u64,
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

impl Library {
    #[must_use]
    pub fn empty() -> Self {
        Self {
            templates: Vec::new(),
            carousels: Vec::new(),
            visuals: 1,
            next_id: 1,
            images_dirty: false,
            image_generation: 0,
        }
    }

    pub fn load() -> Result<Self, String> {
        let root = library_directory();
        let path = root.join("library.txt");
        if !crate::disk::exists(&path) {
            return Ok(Self::empty());
        }
        Self::load_from(&root)
    }

    pub fn create_template(&mut self, name: String, ratio: AspectRatio, cover: Blob) -> u64 {
        let id = self.alloc();
        self.templates.push(Template {
            id,
            name,
            cover,
            layout: Layout::new(ratio),
        });
        self.touch_images();
        id
    }

    pub fn delete_template(&mut self, id: u64) -> bool {
        self.remove_where(|library| {
            let before = library.templates.len();
            library.templates.retain(|template| template.id != id);
            library.templates.len() != before
        })
    }

    pub fn template_from_carousel(&mut self, id: u64) -> Option<u64> {
        let (name, mut layout) = {
            let source = self.carousels.iter().find(|carousel| carousel.id == id)?;
            (source.name.clone(), source.layout.clone())
        };
        for frame in &mut layout.frames {
            frame.photo = None;
        }
        let template_id = self.alloc();
        self.templates.push(Template {
            id: template_id,
            name,
            cover: blank_template_cover(),
            layout,
        });
        self.touch_images();
        Some(template_id)
    }

    pub fn duplicate_carousel(&mut self, id: u64) -> Option<u64> {
        let index = self
            .carousels
            .iter()
            .position(|carousel| carousel.id == id)?;
        let (name, layout, photos, disk, cover, grid_cells, snapshot_seed) = {
            let source = &self.carousels[index];
            (
                format!("{} copy", source.name),
                source.layout.clone(),
                source.photos.clone(),
                source.disk.clone(),
                source.cover.clone(),
                source.grid_cells,
                source.snapshots.clone(),
            )
        };
        let new_id = self.alloc();
        copy_scope_files(
            DiskScope::carousel(id),
            DiskScope::carousel(new_id),
            &disk,
            cover.as_ref(),
        );
        let mut disk = disk;
        for meta in disk.values_mut() {
            meta.file = None;
        }
        let mut snapshots = Vec::with_capacity(snapshot_seed.len());
        for mut snapshot in snapshot_seed {
            let old_sid = snapshot.id;
            let snapshot_id = self.alloc();
            copy_scope_files(
                DiskScope::snapshot(id, old_sid),
                DiskScope::snapshot(new_id, snapshot_id),
                &snapshot.disk,
                snapshot.cover.as_ref(),
            );
            for meta in snapshot.disk.values_mut() {
                meta.file = None;
            }
            snapshot.id = snapshot_id;
            snapshots.push(snapshot);
        }
        self.carousels.insert(
            index + 1,
            Carousel {
                id: new_id,
                name,
                layout,
                photos,
                disk,
                cover,
                grid_cells,
                snapshots,
                library_photos: Vec::new(),
                next_photo_id: 1,
            },
        );
        self.touch_images();
        Some(new_id)
    }

    pub fn import_carousel(&mut self, mut carousel: Carousel) -> u64 {
        let id = self.alloc();
        carousel.id = id;
        self.carousels.push(carousel);
        self.touch_images();
        id
    }

    pub fn delete_carousel(&mut self, id: u64) -> bool {
        self.remove_where(|library| {
            let before = library.carousels.len();
            library.carousels.retain(|carousel| carousel.id != id);
            library.carousels.len() != before
        })
    }

    fn remove_where(&mut self, remove: impl FnOnce(&mut Self) -> bool) -> bool {
        let removed = remove(self);
        if removed {
            self.touch_images();
        }
        removed
    }

    pub fn create_snapshot(&mut self, carousel_id: u64, name: &str) -> Option<u64> {
        let name = name.trim().to_string();
        if name.is_empty() {
            return None;
        }
        let snapshot_id = self.alloc();
        let carousel = self
            .carousels
            .iter_mut()
            .find(|carousel| carousel.id == carousel_id)?;
        copy_scope_files(
            DiskScope::carousel(carousel_id),
            DiskScope::snapshot(carousel_id, snapshot_id),
            &carousel.disk,
            carousel.cover.as_ref(),
        );
        carousel.snapshots.push(Snapshot {
            id: snapshot_id,
            name,
            layout: carousel.layout.clone(),
            photos: carousel.photos.clone(),
            disk: carousel
                .disk
                .iter()
                .map(|(frame_id, meta)| {
                    (
                        *frame_id,
                        PhotoDisk {
                            ext: meta.ext.clone(),
                            source: meta.source.clone(),
                            file: None,
                        },
                    )
                })
                .collect(),
            cover: carousel.cover.clone(),
            grid_cells: carousel.grid_cells,
        });
        self.touch_images();
        Some(snapshot_id)
    }

    pub fn apply_snapshot(&mut self, carousel_id: u64, snapshot_id: u64) -> bool {
        let Some(carousel) = self
            .carousels
            .iter_mut()
            .find(|carousel| carousel.id == carousel_id)
        else {
            return false;
        };
        let Some(snapshot) = carousel
            .snapshots
            .iter()
            .find(|snapshot| snapshot.id == snapshot_id)
            .cloned()
        else {
            return false;
        };
        copy_scope_files(
            DiskScope::snapshot(carousel_id, snapshot_id),
            DiskScope::carousel(carousel_id),
            &snapshot.disk,
            snapshot.cover.as_ref(),
        );
        carousel.layout = snapshot.layout;
        carousel.photos = snapshot.photos;
        carousel.disk = snapshot.disk;
        carousel.cover = snapshot.cover;
        carousel.grid_cells = snapshot.grid_cells;
        self.touch_images();
        true
    }

    pub fn delete_snapshot(&mut self, carousel_id: u64, snapshot_id: u64) -> bool {
        self.remove_where(|library| {
            let Some(carousel) = library
                .carousels
                .iter_mut()
                .find(|carousel| carousel.id == carousel_id)
            else {
                return false;
            };
            let before = carousel.snapshots.len();
            carousel
                .snapshots
                .retain(|snapshot| snapshot.id != snapshot_id);
            carousel.snapshots.len() != before
        })
    }

    pub fn touch_carousel(&mut self, id: u64) {
        let Some(index) = self.carousels.iter().position(|carousel| carousel.id == id) else {
            return;
        };
        if index + 1 == self.carousels.len() {
            return;
        }
        let carousel = self.carousels.remove(index);
        self.carousels.push(carousel);
    }
}

impl Library {
    pub fn create_carousel(&mut self) -> u64 {
        let name = fresh_carousel_name(&self.carousels);
        let id = self.alloc();
        let mut layout = Layout::new(AspectRatio::FOUR_FIVE);
        layout.add_frame(0);
        self.carousels.push(Carousel {
            id,
            name,
            layout,
            photos: HashMap::new(),
            disk: HashMap::new(),
            cover: None,
            grid_cells: DEFAULT_GRID_CELLS,
            snapshots: Vec::new(),
            library_photos: Vec::new(),
            next_photo_id: 1,
        });
        id
    }

    pub fn instantiate(&mut self, template_id: u64) -> Option<u64> {
        let template = self
            .templates
            .iter()
            .find(|template| template.id == template_id)?;
        let name = template.name.clone();
        let mut layout = template.layout.clone();
        for frame in &mut layout.frames {
            frame.photo = None;
        }
        let id = self.alloc();
        self.carousels.push(Carousel {
            id,
            name,
            layout,
            photos: HashMap::new(),
            disk: HashMap::new(),
            cover: None,
            grid_cells: DEFAULT_GRID_CELLS,
            snapshots: Vec::new(),
            library_photos: Vec::new(),
            next_photo_id: 1,
        });
        Some(id)
    }

    pub fn add_library_photo(
        &mut self,
        carousel_id: u64,
        photo: NewLibraryPhoto,
        staged: &Path,
    ) -> Result<u64, String> {
        let photo_id = {
            let Some(carousel) = self
                .carousels
                .iter_mut()
                .find(|carousel| carousel.id == carousel_id)
            else {
                return Err("Carousel is not available".to_string());
            };
            let photo_id = carousel.next_photo_id.max(1);
            carousel.next_photo_id = photo_id.saturating_add(1);
            let images = library_directory().join("images");
            crate::disk::create_dir_all(&images)
                .map_err(|error| format!("Could not save the photo: {error}"))?;
            let destination =
                images.join(DiskScope::carousel(carousel_id).library_file(photo_id, &photo.ext));
            crate::disk::rename(staged, &destination)
                .map_err(|error| format!("Could not save the photo: {error}"))?;
            carousel.library_photos.push(LibraryPhoto {
                id: photo_id,
                name: photo.name,
                ext: photo.ext,
                width: photo.width,
                height: photo.height,
                source: photo.source,
            });
            photo_id
        };
        self.touch_images();
        Ok(photo_id)
    }

    pub fn remove_library_photos(&mut self, carousel_id: u64, ids: &HashSet<u64>) -> bool {
        let Some(carousel) = self
            .carousels
            .iter_mut()
            .find(|carousel| carousel.id == carousel_id)
        else {
            return false;
        };
        let before = carousel.library_photos.len();
        carousel
            .library_photos
            .retain(|item| !ids.contains(&item.id));
        if carousel.library_photos.len() == before {
            return false;
        }
        self.touch_images();
        true
    }

    pub fn set_photo(&mut self, carousel_id: u64, frame_id: FrameId, blob: Blob) {
        let Some(carousel) = self
            .carousels
            .iter_mut()
            .find(|carousel| carousel.id == carousel_id)
        else {
            return;
        };
        let shared_file = match &blob.bytes {
            BlobBytes::OnDisk(path) => path
                .file_name()
                .and_then(|name| name.to_str())
                .filter(|name| {
                    let scope = DiskScope::carousel(carousel_id);
                    carousel
                        .library_photos
                        .iter()
                        .any(|item| scope.library_file(item.id, &item.ext) == *name)
                })
                .map(str::to_string),
            BlobBytes::InMemory(_) => None,
        };
        carousel
            .layout
            .fill_frame(frame_id, &blob.name, blob.width, blob.height);
        carousel.disk.insert(
            frame_id,
            PhotoDisk {
                ext: blob.ext.clone(),
                source: blob.source.clone(),
                file: shared_file,
            },
        );
        carousel.photos.insert(frame_id, blob);
        self.touch_images();
    }

    pub fn set_cover(&mut self, carousel_id: u64, cover: Blob) {
        let Some(carousel) = self
            .carousels
            .iter_mut()
            .find(|carousel| carousel.id == carousel_id)
        else {
            return;
        };
        carousel.cover = Some(cover);
        self.touch_images();
    }

    pub fn clear_photos(&mut self, carousel_id: u64) {
        let Some(carousel) = self
            .carousels
            .iter_mut()
            .find(|carousel| carousel.id == carousel_id)
        else {
            return;
        };
        carousel.photos.clear();
    }

    pub fn clear_photo(&mut self, carousel_id: u64, frame_id: FrameId) -> bool {
        let Some(carousel) = self
            .carousels
            .iter_mut()
            .find(|carousel| carousel.id == carousel_id)
        else {
            return false;
        };
        let cleared = carousel.layout.clear_photo(frame_id);
        carousel.photos.remove(&frame_id);
        carousel.disk.remove(&frame_id);
        if cleared {
            self.touch_images();
        }
        cleared
    }

    #[must_use]
    pub fn snapshot(&self) -> LibrarySnapshot {
        let keep = referenced_image_names(self);
        LibrarySnapshot {
            generation: self.image_generation,
            text: codec::serialize(self),
            images: self.images_dirty.then(|| image_files(self)),
            keep,
        }
    }

    pub fn stored_generation(&mut self, generation: u64, root: &Path) {
        #[cfg(target_arch = "wasm32")]
        let _ = root;
        if self.image_generation == generation {
            self.images_dirty = false;
            #[cfg(not(target_arch = "wasm32"))]
            self.release_saved_bytes(root);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn release_saved_bytes(&mut self, root: &Path) {
        let images = root.join("images");
        for template in &mut self.templates {
            template
                .cover
                .set_on_disk(images.join(template_cover_file(template.id, &template.cover.ext)));
        }
        for carousel in &mut self.carousels {
            let scope = DiskScope::carousel(carousel.id);
            if let Some(cover) = &mut carousel.cover {
                cover.set_on_disk(images.join(scope.cover_file(&cover.ext)));
            }
            for (frame_id, blob) in &mut carousel.photos {
                let file_name = carousel.disk.get(frame_id).map_or_else(
                    || scope.photo_file(*frame_id, &blob.ext),
                    |meta| meta.file_name(scope, *frame_id),
                );
                blob.set_on_disk(images.join(file_name));
            }
            for snapshot in &mut carousel.snapshots {
                let scope = DiskScope::snapshot(carousel.id, snapshot.id);
                if let Some(cover) = &mut snapshot.cover {
                    cover.set_on_disk(images.join(scope.cover_file(&cover.ext)));
                }
                for (frame_id, blob) in &mut snapshot.photos {
                    let file_name = snapshot.disk.get(frame_id).map_or_else(
                        || scope.photo_file(*frame_id, &blob.ext),
                        |meta| meta.file_name(scope, *frame_id),
                    );
                    blob.set_on_disk(images.join(file_name));
                }
            }
        }
    }

    pub(crate) fn touch_images(&mut self) {
        self.images_dirty = true;
        self.image_generation = self.image_generation.wrapping_add(1);
    }

    fn alloc(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn load_from(root: &Path) -> Result<Self, String> {
        let text = crate::disk::read_to_string(root.join("library.txt"))
            .map_err(|error| error.to_string())?;
        codec::parse_library(&text, root)
    }

    #[cfg(test)]
    fn store_to(&mut self, root: &Path) -> Result<(), String> {
        let snapshot = self.snapshot();
        write_snapshot(root, &snapshot)?;
        self.stored_generation(snapshot.generation, root);
        Ok(())
    }
}
