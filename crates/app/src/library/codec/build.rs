use std::collections::HashMap;
use std::path::{Path, PathBuf};

use pudduscroll_core::{
    AspectRatio, Crop, CropPreset, Frame, FrameId, FramePhoto, Layout, clamp_photo_zoom,
    normalize_rotation,
};

use crate::library::{
    Carousel, DiskScope, LibraryPhoto, PhotoDisk, Snapshot, Template, clamp_grid_cells,
    placeholder_blob, template_cover_file,
};

pub(super) struct FrameBuild {
    pub(super) id: FrameId,
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) w: f32,
    pub(super) h: f32,
    pub(super) z: i32,
    pub(super) border: f32,
    pub(super) border_color: [u8; 4],
    pub(super) rotation: f32,
    pub(super) photo: Option<PhotoBuild>,
}

pub(super) struct PhotoBuild {
    pub(super) name: String,
    pub(super) image_width: u32,
    pub(super) image_height: u32,
    pub(super) pan_x: f32,
    pub(super) pan_y: f32,
    pub(super) crop: Crop,
    pub(super) preset: CropPreset,
    pub(super) ext: String,
    pub(super) rotation: f32,
    pub(super) zoom: f32,
    pub(super) flip_x: bool,
    pub(super) flip_y: bool,
    pub(super) source: Option<String>,
    pub(super) file: Option<String>,
}

pub(super) struct ItemHeader {
    pub(super) id: u64,
    pub(super) name: String,
    pub(super) ratio: AspectRatio,
    pub(super) canvases: usize,
    pub(super) cover_ext: String,
    pub(super) frames: Vec<FrameBuild>,
}

impl ItemHeader {
    pub(super) fn new(id: u64) -> Self {
        Self {
            id,
            name: String::new(),
            ratio: AspectRatio::FOUR_FIVE,
            canvases: 1,
            cover_ext: String::new(),
            frames: Vec::new(),
        }
    }

    fn layout_with_frames(&self, disk: Option<&mut HashMap<FrameId, PhotoDisk>>) -> Layout {
        let mut layout = Layout::new(self.ratio);
        layout.set_canvas_count(self.canvases);
        push_meta_frames(&mut layout, &self.frames, disk);
        layout
    }
}

pub(super) struct TemplateBuild {
    pub(super) header: ItemHeader,
}

pub(super) struct TrayBuild {
    pub(super) id: u64,
    pub(super) ext: String,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) name: String,
    pub(super) source: Option<String>,
}

pub(super) struct CarouselBuild {
    pub(super) header: ItemHeader,
    pub(super) grid_cells: i32,
    pub(super) snapshots: Vec<SnapshotBuild>,
    pub(super) open_snapshot: Option<SnapshotBuild>,
    pub(super) tray: Vec<TrayBuild>,
}

pub(super) struct SnapshotBuild {
    pub(super) header: ItemHeader,
    pub(super) grid_cells: i32,
}

pub(super) struct CarouselFinish {
    pub(super) carousel: Carousel,
    pub(super) cover_path: Option<PathBuf>,
    pub(super) snapshot_covers: Vec<(usize, PathBuf)>,
}

impl TemplateBuild {
    pub(super) fn finish(self, root: &Path) -> Result<(Template, PathBuf), String> {
        let header = self.header;
        if header.name.trim().is_empty() {
            return Err(format!("template {} has no name", header.id));
        }
        if header.cover_ext.is_empty() {
            return Err(format!("template {} has no cover", header.id));
        }
        let path = root
            .join("images")
            .join(template_cover_file(header.id, &header.cover_ext));
        let layout = header.layout_with_frames(None);
        Ok((
            Template {
                id: header.id,
                name: header.name,
                cover: placeholder_blob(&header.cover_ext),
                layout,
            },
            path,
        ))
    }
}

impl CarouselBuild {
    pub(super) fn seal_snapshot(&mut self) {
        if let Some(snapshot) = self.open_snapshot.take() {
            self.snapshots.push(snapshot);
        }
    }

    pub(super) fn finish(mut self, root: &Path) -> Result<CarouselFinish, String> {
        self.seal_snapshot();
        let header = self.header;
        if header.name.trim().is_empty() {
            return Err(format!("carousel {} has no name", header.id));
        }
        let mut disk = HashMap::new();
        let layout = header.layout_with_frames(Some(&mut disk));
        let cover_path = (!header.cover_ext.is_empty()).then(|| {
            root.join("images")
                .join(DiskScope::carousel(header.id).cover_file(&header.cover_ext))
        });
        let mut snapshot_covers = Vec::new();
        let mut snapshots = Vec::with_capacity(self.snapshots.len());
        for (index, build) in self.snapshots.into_iter().enumerate() {
            let (snapshot, cover) = build.finish(root, header.id)?;
            if let Some(path) = cover {
                snapshot_covers.push((index, path));
            }
            snapshots.push(snapshot);
        }
        let library_photos: Vec<LibraryPhoto> = self
            .tray
            .into_iter()
            .map(|item| LibraryPhoto {
                id: item.id,
                name: item.name,
                ext: item.ext,
                width: item.width,
                height: item.height,
                source: item.source,
            })
            .collect();
        let next_photo_id = library_photos
            .iter()
            .map(|item| item.id)
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        Ok(CarouselFinish {
            carousel: Carousel {
                id: header.id,
                name: header.name,
                layout,
                photos: HashMap::new(),
                disk,
                cover: None,
                grid_cells: clamp_grid_cells(self.grid_cells),
                snapshots,
                library_photos,
                next_photo_id,
            },
            cover_path,
            snapshot_covers,
        })
    }
}

impl SnapshotBuild {
    fn finish(self, root: &Path, carousel_id: u64) -> Result<(Snapshot, Option<PathBuf>), String> {
        let header = self.header;
        if header.name.trim().is_empty() {
            return Err(format!("snapshot {} has no name", header.id));
        }
        let mut disk = HashMap::new();
        let layout = header.layout_with_frames(Some(&mut disk));
        let cover_path = (!header.cover_ext.is_empty()).then(|| {
            root.join("images")
                .join(DiskScope::snapshot(carousel_id, header.id).cover_file(&header.cover_ext))
        });
        Ok((
            Snapshot {
                id: header.id,
                name: header.name,
                layout,
                photos: HashMap::new(),
                disk,
                cover: None,
                grid_cells: clamp_grid_cells(self.grid_cells),
            },
            cover_path,
        ))
    }
}

fn push_meta_frames(
    layout: &mut Layout,
    frames: &[FrameBuild],
    mut disk: Option<&mut HashMap<FrameId, PhotoDisk>>,
) {
    for source in frames {
        let mut frame = Frame {
            id: source.id,
            x: source.x,
            y: source.y,
            w: source.w,
            h: source.h,
            z: source.z,
            border: source.border,
            border_color: source.border_color,
            rotation: source.rotation,
            photo: None,
        };
        if let Some(photo) = &source.photo {
            frame.photo = Some(FramePhoto {
                name: photo.name.clone(),
                image_width: photo.image_width.max(1),
                image_height: photo.image_height.max(1),
                pan_x: photo.pan_x.clamp(0.0, 1.0),
                pan_y: photo.pan_y.clamp(0.0, 1.0),
                zoom: clamp_photo_zoom(photo.zoom),
                crop: photo.crop.clamp(),
                preset: photo.preset,
                rotation: normalize_rotation(photo.rotation),
                flip_x: photo.flip_x,
                flip_y: photo.flip_y,
            });
            if let Some(disk) = disk.as_mut() {
                disk.insert(
                    source.id,
                    PhotoDisk {
                        ext: photo.ext.clone(),
                        source: photo.source.clone(),
                        file: photo.file.clone(),
                    },
                );
            }
        }
        layout.restore_frame(frame);
    }
}
