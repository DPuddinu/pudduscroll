mod blob;
mod carousels;
mod codec;
mod model;
mod package;
mod photos;
mod storage;
#[cfg(test)]
mod tests;

use std::path::Path;

use pudduscroll_core::CANVAS_GRID;

pub use blob::{Blob, BlobBytes, ImageSource, LibrarySnapshot, SaveRequest, SnapshotImage};
use blob::{COVER_THUMB_EDGE, next_blob_uid};
use model::DiskScope;
pub use model::{Carousel, LibraryPhoto, NewLibraryPhoto, PhotoDisk, Snapshot, Template};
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
use storage::{image_files, placeholder_blob, referenced_image_names, template_cover_file};
pub use storage::{library_directory, load_blob, write_snapshot};

pub(crate) const MIN_GRID_CELLS: i32 = 2;
pub(crate) const MAX_GRID_CELLS: i32 = 16;
pub(crate) const DEFAULT_GRID_CELLS: i32 = CANVAS_GRID as i32;
pub(crate) const MAX_LINK_BYTES: u64 = 32 * 1024 * 1024;

pub(crate) fn clamp_grid_cells(cells: i32) -> i32 {
    cells.clamp(MIN_GRID_CELLS, MAX_GRID_CELLS)
}

pub struct Library {
    pub templates: Vec<Template>,
    pub carousels: Vec<Carousel>,
    pub visuals: u64,
    pub(super) next_id: u64,
    images_dirty: bool,
    image_generation: u64,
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

    fn remove_where(&mut self, remove: impl FnOnce(&mut Self) -> bool) -> bool {
        let removed = remove(self);
        if removed {
            self.touch_images();
        }
        removed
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
