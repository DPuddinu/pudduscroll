use std::collections::HashSet;
use std::path::Path;

use pudduscroll_core::FrameId;

use super::{
    Blob, BlobBytes, DiskScope, Library, LibraryPhoto, NewLibraryPhoto, PhotoDisk,
    library_directory,
};

impl Library {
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
}
