use std::path::Path;

use super::build::{
    CarouselBuild, FrameBuild, ItemHeader, PhotoBuild, SnapshotBuild, TemplateBuild, TrayBuild,
};
use super::covers::{CoverJob, fill_covers};
use super::text::{parse_frame, parse_photo, parse_quoted, parse_ratio, parse_u64, split_word};
use crate::library::{DEFAULT_GRID_CELLS, Library, MAX_GRID_CELLS};

#[derive(Clone, Copy)]
enum ItemKind {
    Template,
    Carousel,
    Snapshot,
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

pub(in crate::library) fn parse_library(text: &str, root: &Path) -> Result<Library, String> {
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
