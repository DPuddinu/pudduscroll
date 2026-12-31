mod codec;
mod codec_text;
mod package;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use image::RgbaImage;
use pudduscroll_core::{AspectRatio, CANVAS_GRID, FrameId, Layout, raster_from_bytes};

#[cfg(not(target_arch = "wasm32"))]
pub(crate) use package::download_image;
#[cfg(any(test, target_arch = "wasm32"))]
pub(crate) use package::pasted_image;
pub(crate) use package::{
    blank_template_cover, blob_from_cover_image, carousel_package, clipboard_has_image,
    clipboard_image, clipboard_image_stamp, direct_image_url, linked_image, load_frame_photo,
    read_carousel_package,
};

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
    pub blob: Blob,
}

#[derive(Clone)]
pub struct Blob {
    pub name: String,
    pub ext: String,
    pub bytes: Arc<[u8]>,
    pub width: u32,
    pub height: u32,
    pub proxy: Arc<RgbaImage>,
    profile: Option<Arc<[u8]>>,
    screen_cache: Arc<Mutex<Option<Arc<RgbaImage>>>>,
    pub source: Option<String>,
}

impl Blob {
    pub(crate) fn screen(&self) -> Arc<RgbaImage> {
        let mut slot = self
            .screen_cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(image) = slot.as_ref() {
            return Arc::clone(image);
        }
        let image = crate::color::for_display(&self.proxy, self.profile.as_deref());
        *slot = Some(Arc::clone(&image));
        image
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
pub struct LibrarySnapshot {
    pub generation: u64,
    pub text: String,
    pub images: Option<Vec<(String, Arc<[u8]>)>>,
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
            disk: carousel.disk.clone(),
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

    pub fn add_library_photo(&mut self, carousel_id: u64, blob: Blob) -> Option<u64> {
        let carousel = self
            .carousels
            .iter_mut()
            .find(|carousel| carousel.id == carousel_id)?;
        let photo_id = carousel.next_photo_id.max(1);
        carousel.next_photo_id = photo_id.saturating_add(1);
        carousel
            .library_photos
            .push(LibraryPhoto { id: photo_id, blob });
        self.touch_images();
        Some(photo_id)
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
        carousel
            .layout
            .fill_frame(frame_id, &blob.name, blob.width, blob.height);
        carousel.disk.insert(
            frame_id,
            PhotoDisk {
                ext: blob.ext.clone(),
                source: blob.source.clone(),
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

    pub fn stored_generation(&mut self, generation: u64) {
        if self.image_generation == generation {
            self.images_dirty = false;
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
        self.stored_generation(snapshot.generation);
        Ok(())
    }
}

pub fn write_snapshot(root: &Path, snapshot: &LibrarySnapshot) -> Result<(), String> {
    crate::disk::create_dir_all(root.join("images")).map_err(|error| error.to_string())?;
    if let Some(images) = &snapshot.images {
        write_named_images(root, images, &snapshot.keep)?;
    }
    let destination = root.join("library.txt");
    let temporary = root.join("library.txt.tmp");
    crate::disk::write(&temporary, &snapshot.text).map_err(|error| error.to_string())?;
    let _ = crate::disk::remove_file(&destination);
    crate::disk::rename(&temporary, &destination).map_err(|error| error.to_string())?;
    crate::disk::sync();
    Ok(())
}

#[must_use]
pub fn library_directory() -> PathBuf {
    #[cfg(target_arch = "wasm32")]
    {
        return PathBuf::from("pudduscroll");
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        if let Some(dir) = std::env::var_os("LOCALAPPDATA") {
            return PathBuf::from(dir).join("pudduscroll");
        }
        if let Some(dir) = std::env::var_os("XDG_DATA_HOME") {
            return PathBuf::from(dir).join("pudduscroll");
        }
        if let Some(home) = std::env::var_os("HOME") {
            let home = PathBuf::from(home);
            if cfg!(target_os = "macos") {
                return home
                    .join("Library")
                    .join("Application Support")
                    .join("pudduscroll");
            }
            return home.join(".local").join("share").join("pudduscroll");
        }
        PathBuf::from("pudduscroll")
    }
}

pub fn load_blob(path: &Path) -> Result<Blob, String> {
    let bytes = crate::disk::read(path)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
    decode_blob(path, bytes)
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn load_library_blob(path: &Path) -> Result<Blob, String> {
    let mut blob = load_blob(path)?;
    blob.source = Some(path.to_string_lossy().to_string());
    Ok(blob)
}

pub(crate) fn make_library_thumbnail(blob: &Blob, max_edge: u32) -> RgbaImage {
    let screen = blob.screen();
    let (w, h) = (screen.width(), screen.height());
    let edge = w.max(h);
    if edge <= max_edge || max_edge == 0 {
        return (*screen).clone();
    }
    let scale = max_edge as f32 / edge as f32;
    let tw = ((w as f32 * scale).round() as u32).max(1);
    let th = ((h as f32 * scale).round() as u32).max(1);
    image::imageops::resize(&*screen, tw, th, image::imageops::FilterType::Triangle)
}

fn decode_blob(path: &Path, bytes: Vec<u8>) -> Result<Blob, String> {
    let raster = raster_from_bytes(&bytes)
        .map_err(|error| format!("Could not decode {}: {error}", path.display()))?;
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("photo")
        .to_string();
    let profile = crate::color::embedded_profile(&bytes).map(Arc::from);
    Ok(Blob {
        name,
        ext: image_ext(path),
        width: raster.width.max(1),
        height: raster.height.max(1),
        bytes: Arc::from(bytes),
        proxy: Arc::new(raster.proxy),
        profile,
        screen_cache: Arc::new(Mutex::new(None)),
        source: None,
    })
}

pub(crate) fn blob_from_bytes(name: &str, bytes: Vec<u8>) -> Result<Blob, String> {
    let format = image::guess_format(&bytes)
        .map_err(|_error| "Photo must be a png, jpeg, or webp".to_string())?;
    let ext = match format {
        image::ImageFormat::Png => "png",
        image::ImageFormat::Jpeg => "jpg",
        image::ImageFormat::WebP => "webp",
        _ => return Err("Photo must be a png, jpeg, or webp".to_string()),
    };
    let raster = raster_from_bytes(&bytes)
        .map_err(|error| format!("Could not decode the photo: {error}"))?;
    let profile = crate::color::embedded_profile(&bytes).map(Arc::from);
    Ok(Blob {
        name: name.to_string(),
        ext: ext.to_string(),
        width: raster.width.max(1),
        height: raster.height.max(1),
        bytes: Arc::from(bytes),
        proxy: Arc::new(raster.proxy),
        profile,
        screen_cache: Arc::new(Mutex::new(None)),
        source: None,
    })
}

pub(super) fn placeholder_blob(ext: &str) -> Blob {
    Blob {
        name: String::new(),
        ext: ext.to_string(),
        width: 1,
        height: 1,
        bytes: Arc::from([]),
        proxy: Arc::new(RgbaImage::from_pixel(1, 1, image::Rgba([0, 0, 0, 0]))),
        profile: None,
        screen_cache: Arc::new(Mutex::new(None)),
        source: None,
    }
}

fn image_ext(path: &Path) -> String {
    match path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("webp") => "webp".to_string(),
        Some("jpg" | "jpeg") => "jpg".to_string(),
        _ => "png".to_string(),
    }
}

pub(super) fn template_cover_file(template_id: u64, ext: &str) -> String {
    format!("t{template_id}.{ext}")
}

fn cover_file(template: &Template) -> String {
    template_cover_file(template.id, &template.cover.ext)
}

fn collect_scope_names(
    names: &mut HashSet<String>,
    scope: DiskScope,
    disk: &HashMap<FrameId, PhotoDisk>,
    cover: Option<&Blob>,
) {
    if let Some(cover) = cover {
        names.insert(scope.cover_file(&cover.ext));
    }
    for (frame_id, meta) in disk {
        names.insert(scope.photo_file(*frame_id, &meta.ext));
    }
}

fn collect_scope_files(
    files: &mut Vec<(String, Arc<[u8]>)>,
    scope: DiskScope,
    disk: &HashMap<FrameId, PhotoDisk>,
    photos: &HashMap<FrameId, Blob>,
    cover: Option<&Blob>,
) {
    if let Some(cover) = cover {
        files.push((scope.cover_file(&cover.ext), Arc::clone(&cover.bytes)));
    }
    for (frame_id, blob) in photos {
        let ext = disk
            .get(frame_id)
            .map_or(blob.ext.as_str(), |meta| meta.ext.as_str());
        files.push((scope.photo_file(*frame_id, ext), Arc::clone(&blob.bytes)));
    }
}

pub(super) fn referenced_image_names(library: &Library) -> HashSet<String> {
    let mut names = HashSet::new();
    for template in &library.templates {
        names.insert(cover_file(template));
    }
    for carousel in &library.carousels {
        collect_scope_names(
            &mut names,
            DiskScope::carousel(carousel.id),
            &carousel.disk,
            carousel.cover.as_ref(),
        );
        for item in &carousel.library_photos {
            names.insert(DiskScope::carousel(carousel.id).library_file(item.id, &item.blob.ext));
        }
        for snapshot in &carousel.snapshots {
            collect_scope_names(
                &mut names,
                DiskScope::snapshot(carousel.id, snapshot.id),
                &snapshot.disk,
                snapshot.cover.as_ref(),
            );
        }
    }
    names
}

fn image_files(library: &Library) -> Vec<(String, Arc<[u8]>)> {
    let mut files = Vec::new();
    for template in &library.templates {
        files.push((cover_file(template), Arc::clone(&template.cover.bytes)));
    }
    for carousel in &library.carousels {
        collect_scope_files(
            &mut files,
            DiskScope::carousel(carousel.id),
            &carousel.disk,
            &carousel.photos,
            carousel.cover.as_ref(),
        );
        for item in &carousel.library_photos {
            files.push((
                DiskScope::carousel(carousel.id).library_file(item.id, &item.blob.ext),
                Arc::clone(&item.blob.bytes),
            ));
        }
        for snapshot in &carousel.snapshots {
            collect_scope_files(
                &mut files,
                DiskScope::snapshot(carousel.id, snapshot.id),
                &snapshot.disk,
                &snapshot.photos,
                snapshot.cover.as_ref(),
            );
        }
    }
    files
}

fn write_named_images(
    root: &Path,
    files: &[(String, Arc<[u8]>)],
    keep: &HashSet<String>,
) -> Result<(), String> {
    let dir = root.join("images");
    crate::disk::create_dir_all(&dir).map_err(|error| error.to_string())?;
    for (name, bytes) in files {
        crate::disk::write(dir.join(name), bytes.as_ref()).map_err(|error| error.to_string())?;
    }
    if let Ok(entries) = crate::disk::list(&dir) {
        for path in entries {
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            if !keep.contains(&name) {
                let _ = crate::disk::remove_file(&path);
            }
        }
    }
    Ok(())
}

fn copy_file_if_present(from: &Path, to: &Path) {
    if crate::disk::exists(from)
        && let Ok(bytes) = crate::disk::read(from)
    {
        let _ = crate::disk::write(to, bytes);
    }
}

fn copy_scope_files(
    from: DiskScope,
    to: DiskScope,
    disk: &HashMap<FrameId, PhotoDisk>,
    cover: Option<&Blob>,
) {
    let dir = library_directory().join("images");
    for (frame_id, meta) in disk {
        copy_file_if_present(
            &dir.join(from.photo_file(*frame_id, &meta.ext)),
            &dir.join(to.photo_file(*frame_id, &meta.ext)),
        );
    }
    if let Some(cover) = cover {
        copy_file_if_present(
            &dir.join(from.cover_file(&cover.ext)),
            &dir.join(to.cover_file(&cover.ext)),
        );
    }
}
