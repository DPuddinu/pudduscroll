use std::collections::HashMap;
use std::fmt::Write;
use std::path::{Path, PathBuf};

use pudduscroll_core::{
    AspectRatio, CANVAS_PRESETS, Crop, CropPreset, Frame, FrameId, FramePhoto, Layout,
    clamp_photo_zoom, normalize_rotation,
};

use super::codec_text::{
    after_quoted, next_f32, next_opt_f32, next_opt_flag, parse_border_color, parse_photo_placement,
    parse_photo_size, parse_quoted, preset_from, preset_token,
};

use super::{
    Blob, Carousel, DEFAULT_GRID_CELLS, DiskScope, Library, LibraryPhoto, MAX_GRID_CELLS,
    PhotoDisk, Snapshot, Template, clamp_grid_cells, load_blob, placeholder_blob,
    template_cover_file,
};

pub(super) fn serialize(library: &Library) -> String {
    let mut out = String::new();
    out.push_str("pudduscroll 1\n");
    let _ = writeln!(out, "next {}", library.next_id);
    for template in &library.templates {
        let _ = writeln!(out, "template {}", template.id);
        out.push_str("name ");
        push_quoted(&mut out, &template.name);
        out.push('\n');
        let _ = writeln!(
            out,
            "ratio {} {}",
            template.layout.ratio.width, template.layout.ratio.height
        );
        let _ = writeln!(out, "canvases {}", template.layout.canvas_count);
        let _ = writeln!(out, "cover {}", template.cover.ext);
        push_frames(&mut out, &template.layout, None, false);
    }
    for carousel in &library.carousels {
        push_carousel(&mut out, carousel, true);
    }
    out
}

pub(super) fn package_text(carousel: &Carousel) -> String {
    let mut out = String::new();
    out.push_str("pudduscroll 1\n");
    let _ = writeln!(out, "next {}", carousel.id.saturating_add(1).max(1));
    push_carousel(&mut out, carousel, false);
    out
}

fn push_carousel_body(
    out: &mut String,
    name: &str,
    layout: &Layout,
    grid_cells: i32,
    cover: Option<&Blob>,
    disk: &HashMap<FrameId, PhotoDisk>,
    include_shared_files: bool,
) {
    out.push_str("name ");
    push_quoted(out, name);
    out.push('\n');
    let _ = writeln!(out, "ratio {} {}", layout.ratio.width, layout.ratio.height);
    let _ = writeln!(out, "canvases {}", layout.canvas_count);
    let _ = writeln!(out, "squares {}", clamp_grid_cells(grid_cells));
    if let Some(cover) = cover {
        let _ = writeln!(out, "cover {}", cover.ext);
    }
    push_frames(out, layout, Some(disk), include_shared_files);
}

fn push_carousel(out: &mut String, carousel: &Carousel, include_shared_files: bool) {
    let _ = writeln!(out, "carousel {}", carousel.id);
    push_carousel_body(
        out,
        &carousel.name,
        &carousel.layout,
        carousel.grid_cells,
        carousel.cover.as_ref(),
        &carousel.disk,
        include_shared_files,
    );
    for item in &carousel.library_photos {
        let _ = write!(
            out,
            "tray {} {} {} {} ",
            item.id, item.ext, item.width, item.height
        );
        push_quoted(out, &item.name);
        out.push('\n');
        if let Some(source) = item.source.as_deref().filter(|s| !s.is_empty()) {
            out.push_str("tray_source ");
            push_quoted(out, source);
            out.push('\n');
        }
    }
    for snapshot in &carousel.snapshots {
        let _ = writeln!(out, "snapshot {}", snapshot.id);
        push_carousel_body(
            out,
            &snapshot.name,
            &snapshot.layout,
            snapshot.grid_cells,
            snapshot.cover.as_ref(),
            &snapshot.disk,
            include_shared_files,
        );
    }
}

fn push_frames(
    out: &mut String,
    layout: &Layout,
    disk: Option<&HashMap<FrameId, PhotoDisk>>,
    include_shared_files: bool,
) {
    for frame in &layout.frames {
        let _ = writeln!(
            out,
            "frame {} {:.6} {:.6} {:.6} {:.6} {} {:.6} {} {} {} {:.6}",
            frame.id.0,
            frame.x,
            frame.y,
            frame.w,
            frame.h,
            frame.z,
            frame.border,
            frame.border_color[0],
            frame.border_color[1],
            frame.border_color[2],
            frame.rotation
        );
        let Some(photo) = &frame.photo else {
            continue;
        };
        let Some(disk) = disk else {
            continue;
        };
        let Some(meta) = disk.get(&frame.id) else {
            continue;
        };
        out.push_str("photo ");
        push_quoted(out, &photo.name);
        let _ = writeln!(
            out,
            " {} {} {:.6} {:.6} {:.6} {:.6} {:.6} {:.6} {} {} {:.6} {:.6} {} {}",
            photo.image_width,
            photo.image_height,
            photo.pan_x,
            photo.pan_y,
            photo.crop.x,
            photo.crop.y,
            photo.crop.w,
            photo.crop.h,
            preset_token(photo.preset),
            meta.ext,
            photo.rotation,
            photo.zoom,
            u8::from(photo.flip_x),
            u8::from(photo.flip_y)
        );
        if let Some(source) = meta.source.as_deref().filter(|source| !source.is_empty()) {
            out.push_str("source ");
            push_quoted(out, source);
            out.push('\n');
        }
        if include_shared_files
            && let Some(file) = meta.file.as_deref().filter(|file| !file.is_empty())
        {
            out.push_str("photo_file ");
            push_quoted(out, file);
            out.push('\n');
        }
    }
}

fn push_quoted(out: &mut String, text: &str) {
    out.push('"');
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' | '\r' => out.push(' '),
            other => out.push(other),
        }
    }
    out.push('"');
}

struct ParserState {
    library: Library,
    kind: Option<ItemKind>,
    template: Option<TemplateBuild>,
    carousel: Option<CarouselBuild>,
    covers: Vec<CoverJob>,
    saw_header: bool,
}

impl ParserState {
    fn new() -> Self {
        Self {
            library: Library::empty(),
            kind: None,
            template: None,
            carousel: None,
            covers: Vec::new(),
            saw_header: false,
        }
    }

    fn apply_line(
        &mut self,
        word: &str,
        rest: &str,
        place: usize,
        root: &Path,
    ) -> Result<(), String> {
        match word {
            "pudduscroll" => self.read_header(rest, place),
            "next" => {
                self.library.next_id = parse_u64(rest, place)?;
                Ok(())
            }
            "template" => self.start_item(ItemKind::Template, rest, place, root),
            "carousel" => self.start_item(ItemKind::Carousel, rest, place, root),
            "snapshot" => self.start_snapshot(rest, place),
            "name" | "ratio" | "canvases" | "cover" | "frame" => {
                self.apply_header_field(word, rest, place)
            }
            "squares" => self.set_squares(rest, place),
            "photo" => self.set_photo(rest, place),
            "source" => {
                let source = parse_quoted(rest, place)?;
                self.last_carousel_photo(place, "source")?.source = Some(source);
                Ok(())
            }
            "photo_file" => self.set_photo_file(rest, place),
            "tray" => self.add_tray(rest, place),
            "tray_source" => self.set_tray_source(rest, place),
            _ => Err(format!("line {place}: unknown {word}")),
        }
    }

    fn apply_header_field(&mut self, word: &str, rest: &str, place: usize) -> Result<(), String> {
        let header = self.active_header(place, word)?;
        match word {
            "name" => header.name = parse_quoted(rest, place)?,
            "ratio" => header.ratio = parse_ratio(rest, place)?,
            "canvases" => header.canvases = parse_u64(rest, place)? as usize,
            "cover" => header.cover_ext = rest.to_string(),
            "frame" => header.frames.push(parse_frame(rest, place)?),
            _ => {}
        }
        Ok(())
    }

    fn read_header(&mut self, rest: &str, place: usize) -> Result<(), String> {
        if rest != "1" {
            return Err(format!("line {place}: unknown library version"));
        }
        self.saw_header = true;
        Ok(())
    }

    fn start_item(
        &mut self,
        kind: ItemKind,
        rest: &str,
        place: usize,
        root: &Path,
    ) -> Result<(), String> {
        self.flush_open(root)?;
        let header = ItemHeader::new(parse_u64(rest, place)?);
        self.kind = Some(kind);
        match kind {
            ItemKind::Template => self.template = Some(TemplateBuild { header }),
            ItemKind::Carousel => {
                self.carousel = Some(CarouselBuild {
                    header,
                    grid_cells: DEFAULT_GRID_CELLS,
                    snapshots: Vec::new(),
                    open_snapshot: None,
                    tray: Vec::new(),
                });
            }
            ItemKind::Snapshot => {}
        }
        Ok(())
    }

    fn start_snapshot(&mut self, rest: &str, place: usize) -> Result<(), String> {
        let id = parse_u64(rest, place)?;
        let build = require_item(&mut self.carousel, place, "carousel")?;
        build.seal_snapshot();
        self.kind = Some(ItemKind::Snapshot);
        build.open_snapshot = Some(SnapshotBuild {
            header: ItemHeader::new(id),
            grid_cells: DEFAULT_GRID_CELLS,
        });
        Ok(())
    }

    fn active_header(&mut self, place: usize, label: &str) -> Result<&mut ItemHeader, String> {
        match self.kind {
            Some(ItemKind::Template) => {
                Ok(&mut require_item(&mut self.template, place, "template")?.header)
            }
            Some(ItemKind::Carousel) => {
                Ok(&mut require_item(&mut self.carousel, place, "carousel")?.header)
            }
            Some(ItemKind::Snapshot) => Ok(&mut snapshot_mut(&mut self.carousel, place)?.header),
            None => Err(format!("line {place}: {label} without an item")),
        }
    }

    fn set_squares(&mut self, rest: &str, place: usize) -> Result<(), String> {
        let cells = i32::try_from(parse_u64(rest, place)?).unwrap_or(MAX_GRID_CELLS);
        match self.kind {
            Some(ItemKind::Carousel) => {
                require_item(&mut self.carousel, place, "carousel")?.grid_cells = cells;
            }
            Some(ItemKind::Snapshot) => snapshot_mut(&mut self.carousel, place)?.grid_cells = cells,
            Some(ItemKind::Template) | None => {
                return Err(format!("line {place}: squares without a carousel"));
            }
        }
        Ok(())
    }

    fn last_carousel_frame(
        &mut self,
        place: usize,
        label: &str,
    ) -> Result<&mut FrameBuild, String> {
        let frames = match self.kind {
            Some(ItemKind::Carousel) => {
                &mut require_item(&mut self.carousel, place, "carousel")?
                    .header
                    .frames
            }
            Some(ItemKind::Snapshot) => &mut snapshot_mut(&mut self.carousel, place)?.header.frames,
            Some(ItemKind::Template) | None => {
                return Err(format!("line {place}: {label} without a carousel"));
            }
        };
        frames
            .last_mut()
            .ok_or_else(|| format!("line {place}: {label} without a frame"))
    }

    fn set_photo(&mut self, rest: &str, place: usize) -> Result<(), String> {
        let photo = parse_photo(rest, place)?;
        self.last_carousel_frame(place, "photo")?.photo = Some(photo);
        Ok(())
    }

    fn last_carousel_photo(
        &mut self,
        place: usize,
        label: &str,
    ) -> Result<&mut PhotoBuild, String> {
        self.last_carousel_frame(place, label)?
            .photo
            .as_mut()
            .ok_or_else(|| format!("line {place}: {label} without a photo"))
    }

    fn set_photo_file(&mut self, rest: &str, place: usize) -> Result<(), String> {
        let file = parse_quoted(rest, place)?;
        let photo = self.last_carousel_photo(place, "photo_file")?;
        if !file.is_empty() {
            photo.file = Some(file);
        }
        Ok(())
    }

    fn add_tray(&mut self, rest: &str, place: usize) -> Result<(), String> {
        let (id_token, rest) = split_word(rest);
        let id = parse_u64(id_token, place)?;
        let (ext_token, after_ext) = split_word(rest);
        if ext_token.is_empty() {
            return Err(format!("line {place}: tray missing extension"));
        }
        let after_ext = after_ext.trim();
        let (width, height, name_rest) = if after_ext.starts_with('"') {
            (0, 0, after_ext)
        } else {
            let (width_token, rest) = split_word(after_ext);
            let (height_token, name_rest) = split_word(rest);
            let width = parse_u64(width_token, place)?;
            let height = parse_u64(height_token, place)?;
            (
                u32::try_from(width).map_err(|_error| format!("line {place}: tray width"))?,
                u32::try_from(height).map_err(|_error| format!("line {place}: tray height"))?,
                name_rest,
            )
        };
        let name = parse_quoted(name_rest, place)?;
        let carousel = require_item(&mut self.carousel, place, "carousel")?;
        carousel.tray.push(TrayBuild {
            id,
            ext: ext_token.to_string(),
            width,
            height,
            name,
            source: None,
        });
        Ok(())
    }

    fn set_tray_source(&mut self, rest: &str, place: usize) -> Result<(), String> {
        let source = parse_quoted(rest, place)?;
        let carousel = require_item(&mut self.carousel, place, "carousel")?;
        let Some(item) = carousel.tray.last_mut() else {
            return Err(format!("line {place}: tray_source without tray"));
        };
        item.source = Some(source);
        Ok(())
    }

    fn flush_open(&mut self, root: &Path) -> Result<(), String> {
        if let Some(build) = self.template.take() {
            let (built, path) = build.finish(root)?;
            let name = built.name.clone();
            let index = self.library.templates.len();
            self.library.templates.push(built);
            self.covers.push(CoverJob::Template { index, path, name });
        }
        if let Some(build) = self.carousel.take() {
            let finished = build.finish(root)?;
            let index = self.library.carousels.len();
            self.library.carousels.push(finished.carousel);
            if let Some(path) = finished.cover_path {
                self.covers.push(CoverJob::Carousel { index, path });
            }
            for (snapshot, path) in finished.snapshot_covers {
                self.covers.push(CoverJob::Snapshot {
                    carousel: index,
                    snapshot,
                    path,
                });
            }
        }
        Ok(())
    }
}

pub(super) fn parse_library(text: &str, root: &Path) -> Result<Library, String> {
    let mut state = ParserState::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let (word, rest) = split_word(line);
        state.apply_line(word, rest, index + 1, root)?;
    }
    if !state.saw_header {
        return Err("library file is missing its header".to_string());
    }
    state.flush_open(root)?;
    fill_covers(&mut state.library, state.covers)?;
    let mut max_id = state.library.next_id.saturating_sub(1);
    for template in &state.library.templates {
        max_id = max_id.max(template.id);
    }
    for carousel in &state.library.carousels {
        max_id = max_id.max(carousel.id);
        for snapshot in &carousel.snapshots {
            max_id = max_id.max(snapshot.id);
        }
    }
    state.library.next_id = state.library.next_id.max(max_id.saturating_add(1)).max(1);
    Ok(state.library)
}

enum CoverJob {
    Template {
        index: usize,
        path: PathBuf,
        name: String,
    },
    Carousel {
        index: usize,
        path: PathBuf,
    },
    Snapshot {
        carousel: usize,
        snapshot: usize,
        path: PathBuf,
    },
}

#[derive(Clone, Copy)]
enum CoverKind {
    Template(usize),
    Carousel(usize),
    Snapshot { carousel: usize, snapshot: usize },
}

fn load_cover_job(job: CoverJob) -> Result<(CoverKind, Blob), String> {
    match job {
        CoverJob::Template { index, path, name } => {
            let mut blob = load_blob(&path)?;
            blob.name = name;
            Ok((CoverKind::Template(index), blob))
        }
        CoverJob::Carousel { index, path } => Ok((CoverKind::Carousel(index), load_blob(&path)?)),
        CoverJob::Snapshot {
            carousel,
            snapshot,
            path,
        } => Ok((
            CoverKind::Snapshot { carousel, snapshot },
            load_blob(&path)?,
        )),
    }
}

fn apply_cover(library: &mut Library, kind: CoverKind, blob: Blob) {
    match kind {
        CoverKind::Template(index) => library.templates[index].cover = blob,
        CoverKind::Carousel(index) => library.carousels[index].cover = Some(blob),
        CoverKind::Snapshot { carousel, snapshot } => {
            library.carousels[carousel].snapshots[snapshot].cover = Some(blob);
        }
    }
}

fn fill_covers(library: &mut Library, jobs: Vec<CoverJob>) -> Result<(), String> {
    if jobs.is_empty() {
        return Ok(());
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::sync::Mutex;
        let workers = std::thread::available_parallelism()
            .map_or(2, |count| count.get().clamp(1, 3))
            .min(jobs.len());
        if workers <= 1 {
            for job in jobs {
                let (kind, blob) = load_cover_job(job)?;
                apply_cover(library, kind, blob);
            }
            return Ok(());
        }
        let queue = Mutex::new(jobs.into_iter());
        let results: Result<Vec<(CoverKind, Blob)>, String> = std::thread::scope(|scope| {
            let mut handles = Vec::with_capacity(workers);
            for _ in 0..workers {
                let queue = &queue;
                handles.push(
                    scope.spawn(move || -> Result<Vec<(CoverKind, Blob)>, String> {
                        let mut loaded = Vec::new();
                        loop {
                            let next = queue
                                .lock()
                                .unwrap_or_else(std::sync::PoisonError::into_inner)
                                .next();
                            let Some(job) = next else {
                                break;
                            };
                            loaded.push(load_cover_job(job)?);
                        }
                        Ok(loaded)
                    }),
                );
            }
            let mut all = Vec::new();
            for handle in handles {
                let part = handle
                    .join()
                    .map_err(|_join| "Cover decode stopped".to_string())??;
                all.extend(part);
            }
            Ok(all)
        });
        for (kind, blob) in results? {
            apply_cover(library, kind, blob);
        }
        Ok(())
    }
    #[cfg(target_arch = "wasm32")]
    {
        for job in jobs {
            let (kind, blob) = load_cover_job(job)?;
            apply_cover(library, kind, blob);
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
enum ItemKind {
    Template,
    Carousel,
    Snapshot,
}

struct FrameBuild {
    id: FrameId,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    z: i32,
    border: f32,
    border_color: [u8; 4],
    rotation: f32,
    photo: Option<PhotoBuild>,
}

struct PhotoBuild {
    name: String,
    image_width: u32,
    image_height: u32,
    pan_x: f32,
    pan_y: f32,
    crop: Crop,
    preset: CropPreset,
    ext: String,
    rotation: f32,
    zoom: f32,
    flip_x: bool,
    flip_y: bool,
    source: Option<String>,
    file: Option<String>,
}

struct ItemHeader {
    id: u64,
    name: String,
    ratio: AspectRatio,
    canvases: usize,
    cover_ext: String,
    frames: Vec<FrameBuild>,
}

impl ItemHeader {
    fn new(id: u64) -> Self {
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

struct TemplateBuild {
    header: ItemHeader,
}

struct TrayBuild {
    id: u64,
    ext: String,
    width: u32,
    height: u32,
    name: String,
    source: Option<String>,
}

struct CarouselBuild {
    header: ItemHeader,
    grid_cells: i32,
    snapshots: Vec<SnapshotBuild>,
    open_snapshot: Option<SnapshotBuild>,
    tray: Vec<TrayBuild>,
}

struct SnapshotBuild {
    header: ItemHeader,
    grid_cells: i32,
}

impl TemplateBuild {
    fn finish(self, root: &Path) -> Result<(Template, PathBuf), String> {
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
    fn seal_snapshot(&mut self) {
        if let Some(snapshot) = self.open_snapshot.take() {
            self.snapshots.push(snapshot);
        }
    }

    fn finish(mut self, root: &Path) -> Result<CarouselFinish, String> {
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

struct CarouselFinish {
    carousel: Carousel,
    cover_path: Option<PathBuf>,
    snapshot_covers: Vec<(usize, PathBuf)>,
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

fn require_item<'a, T>(
    slot: &'a mut Option<T>,
    line: usize,
    label: &str,
) -> Result<&'a mut T, String> {
    slot.as_mut()
        .ok_or_else(|| format!("line {line}: missing {label}"))
}

fn snapshot_mut(
    carousel: &mut Option<CarouselBuild>,
    line: usize,
) -> Result<&mut SnapshotBuild, String> {
    require_item(carousel, line, "carousel")?
        .open_snapshot
        .as_mut()
        .ok_or_else(|| format!("line {line}: missing snapshot"))
}

pub(super) fn split_word(line: &str) -> (&str, &str) {
    let line = line.trim();
    line.split_once(char::is_whitespace)
        .map_or((line, ""), |(word, rest)| (word, rest.trim()))
}

fn parse_u64(text: &str, line: usize) -> Result<u64, String> {
    let token = split_word(text).0;
    token
        .parse::<u64>()
        .map_err(|error| format!("line {line}: expected a number: {error}"))
}

fn parse_ratio(text: &str, line: usize) -> Result<AspectRatio, String> {
    let (width, height) = split_word(text);
    let width = parse_u64(width, line)? as u32;
    let height = parse_u64(height, line)? as u32;
    CANVAS_PRESETS
        .into_iter()
        .find(|preset| preset.width == width && preset.height == height)
        .ok_or_else(|| format!("line {line}: unknown canvas aspect"))
}

#[expect(
    clippy::many_single_char_names,
    reason = "frame records use x, y, w, h, and z"
)]
fn parse_frame(text: &str, line: usize) -> Result<FrameBuild, String> {
    let mut parts = text.split_whitespace();
    let id = parts
        .next()
        .ok_or_else(|| format!("line {line}: frame id"))?
        .parse::<u64>()
        .map_err(|error| format!("line {line}: frame id: {error}"))?;
    let x = next_f32(&mut parts, line, "frame value")?;
    let y = next_f32(&mut parts, line, "frame value")?;
    let w = next_f32(&mut parts, line, "frame value")?;
    let h = next_f32(&mut parts, line, "frame value")?;
    let z = parts
        .next()
        .ok_or_else(|| format!("line {line}: frame layer"))?
        .parse::<i32>()
        .map_err(|error| format!("line {line}: frame layer: {error}"))?;
    let border = next_opt_f32(&mut parts, line, 0.0)?.clamp(0.0, 1.0);
    let border_color = parse_border_color(&mut parts, line)?;
    let rotation = next_opt_f32(&mut parts, line, 0.0)?;
    Ok(FrameBuild {
        id: FrameId(id),
        x,
        y,
        w,
        h,
        z,
        border,
        border_color,
        rotation,
        photo: None,
    })
}

fn parse_photo(text: &str, line: usize) -> Result<PhotoBuild, String> {
    let name = parse_quoted(text, line)?;
    let rest = after_quoted(text).ok_or_else(|| format!("line {line}: photo values"))?;
    let mut parts = rest.split_whitespace();
    let (image_width, image_height) = parse_photo_size(&mut parts, line)?;
    let (pan_x, pan_y, crop) = parse_photo_placement(&mut parts, line, next_f32)?;
    let preset_tok = parts
        .next()
        .ok_or_else(|| format!("line {line}: photo value"))?;
    let preset = preset_from(preset_tok).ok_or_else(|| format!("line {line}: crop preset"))?;
    let ext = parts
        .next()
        .ok_or_else(|| format!("line {line}: photo value"))?
        .to_string();
    let rotation = next_opt_f32(&mut parts, line, 0.0)?;
    let zoom = next_opt_f32(&mut parts, line, 1.0)?;
    let flip_x = next_opt_flag(&mut parts, line)?;
    let flip_y = next_opt_flag(&mut parts, line)?;
    Ok(PhotoBuild {
        name,
        image_width,
        image_height,
        pan_x,
        pan_y,
        crop,
        preset,
        ext,
        rotation,
        zoom,
        flip_x,
        flip_y,
        source: None,
        file: None,
    })
}
