use std::collections::HashMap;

use pudduscroll_core::{AspectRatio, Layout};

use super::package::blank_template_cover;
use super::storage::copy_scope_files;
use super::{
    Blob, Carousel, DEFAULT_GRID_CELLS, DiskScope, Library, PhotoDisk, Snapshot, Template,
};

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

impl Library {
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
