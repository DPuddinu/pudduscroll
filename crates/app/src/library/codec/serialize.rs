use std::collections::HashMap;
use std::fmt::Write;

use pudduscroll_core::{FrameId, Layout};

use super::text::preset_token;
use crate::library::{Blob, Carousel, Library, PhotoDisk, clamp_grid_cells};

pub(in crate::library) fn serialize(library: &Library) -> String {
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

pub(in crate::library) fn package_text(carousel: &Carousel) -> String {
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
