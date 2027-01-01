use eframe::egui;
use image::RgbaImage;
use image::imageops::overlay;
use pudduscroll_core::{
    CoverFit, Crop, Frame, FrameImages, FramePhoto, Handle, Layout, border_thickness, cover_fit,
    frame_local, frame_world, photo_local, photo_on_canvases, render_layout,
};

pub(super) use super::chrome::{
    Glyph, apply_rail_drag, apply_style, icon_button, paint_glyph, rail_pane_heights,
    rail_splitter, rail_weights_from, section_scroll, short_name,
};

use super::{
    ACCENT, CROP_HANDLE_HIT, DEFAULT_EDITOR_ZOOM, EDITOR_ZOOM_SPEED, HAIRLINE, MAX_EDITOR_ZOOM,
    MAX_GRID_CELLS, MIN_GRID_CELLS, OUTSIDE_FRAME_ALPHA, PANEL, PLUS_FILL,
};

pub(super) fn counted(count: usize, one: &str, many: &str) -> String {
    if count == 1 {
        format!("1 {one}")
    } else {
        format!("{count} {many}")
    }
}

pub(super) fn dialog_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(PANEL)
        .inner_margin(16)
        .corner_radius(8)
        .stroke(egui::Stroke::new(1.0, HAIRLINE))
}

pub(super) fn dialog_width(ctx: &egui::Context, want: f32) -> f32 {
    let room = (ctx.content_rect().width() - 32.0).max(1.0);
    want.min(room)
}

pub(super) fn fitted_rect(bounds: egui::Rect, width: f32, height: f32) -> egui::Rect {
    let aspect = width / height.max(1.0);
    let mut fitted_w = bounds.width();
    let mut fitted_h = fitted_w / aspect.max(0.05);
    if fitted_h > bounds.height() {
        fitted_h = bounds.height();
        fitted_w = fitted_h * aspect;
    }
    egui::Rect::from_center_size(bounds.center(), egui::vec2(fitted_w, fitted_h))
}

pub(super) fn paint_plus(painter: &egui::Painter, center: egui::Pos2, radius: f32) {
    painter.circle_filled(center, radius, PLUS_FILL);
    painter.circle_stroke(center, radius, egui::Stroke::new(2.0, ACCENT));
    let arm = radius * 0.46;
    let stroke = egui::Stroke::new(2.0, ACCENT);
    painter.line_segment(
        [center - egui::vec2(arm, 0.0), center + egui::vec2(arm, 0.0)],
        stroke,
    );
    painter.line_segment(
        [center - egui::vec2(0.0, arm), center + egui::vec2(0.0, arm)],
        stroke,
    );
}

pub(super) fn carousel_preview_image(layout: &Layout, images: &FrameImages) -> RgbaImage {
    let canvas_w = 140u32;
    let (width, height) = layout.ratio.export_size(canvas_w);
    let count = layout.canvas_count.max(1) as u32;
    let mut output =
        RgbaImage::from_pixel(width * count, height, image::Rgba([255, 255, 255, 255]));
    for index in 0..layout.canvas_count {
        let canvas = render_layout(layout, index, images, canvas_w);
        overlay(
            &mut output,
            &canvas,
            i64::from(index as u32) * i64::from(width),
            0,
        );
    }
    output
}

pub(super) fn crop_unchanged(a: Crop, b: Crop) -> bool {
    (a.x - b.x).abs() < 1.0e-4
        && (a.y - b.y).abs() < 1.0e-4
        && (a.w - b.w).abs() < 1.0e-4
        && (a.h - b.h).abs() < 1.0e-4
}

pub(super) fn full_image_screen(placed: egui::Rect, crop: Crop) -> egui::Rect {
    let w = placed.width() / crop.w.max(0.02);
    let h = placed.height() / crop.h.max(0.02);
    egui::Rect::from_min_size(
        egui::pos2(placed.min.x - crop.x * w, placed.min.y - crop.y * h),
        egui::vec2(w, h),
    )
}

pub(super) fn image_to_norm(image: egui::Rect, pos: egui::Pos2) -> (f32, f32) {
    (
        (pos.x - image.min.x) / image.width().max(1.0),
        (pos.y - image.min.y) / image.height().max(1.0),
    )
}

pub(super) fn crop_to_screen(image: egui::Rect, crop: Crop) -> egui::Rect {
    egui::Rect::from_min_max(
        egui::pos2(
            image.min.x + crop.x * image.width(),
            image.min.y + crop.y * image.height(),
        ),
        egui::pos2(
            image.min.x + (crop.x + crop.w) * image.width(),
            image.min.y + (crop.y + crop.h) * image.height(),
        ),
    )
}

pub(super) fn paint_crop_veil(painter: &egui::Painter, image: egui::Rect, crop: egui::Rect) {
    let veil = egui::Color32::from_black_alpha(140);
    let crop = crop.intersect(image);
    if !crop.is_positive() {
        painter.rect_filled(image, 0.0, veil);
        return;
    }
    let regions = [
        egui::Rect::from_min_max(image.left_top(), egui::pos2(image.right(), crop.top())),
        egui::Rect::from_min_max(
            egui::pos2(image.left(), crop.bottom()),
            image.right_bottom(),
        ),
        egui::Rect::from_min_max(egui::pos2(image.left(), crop.top()), crop.left_bottom()),
        egui::Rect::from_min_max(crop.right_top(), egui::pos2(image.right(), crop.bottom())),
    ];
    for region in regions {
        if region.is_positive() {
            painter.rect_filled(region, 0.0, veil);
        }
    }
}

pub(super) fn paint_frame(
    painter: &egui::Painter,
    rect: egui::Rect,
    clip: egui::Rect,
    width: f32,
    color: egui::Color32,
) {
    let rect = rect.intersect(clip.shrink(1.0));
    if width <= 0.0 || rect.width() <= width * 2.0 || rect.height() <= width * 2.0 {
        return;
    }
    let bands = [
        egui::Rect::from_min_max(
            rect.left_top(),
            egui::pos2(rect.right(), rect.top() + width),
        ),
        egui::Rect::from_min_max(
            egui::pos2(rect.left(), rect.bottom() - width),
            rect.right_bottom(),
        ),
        egui::Rect::from_min_max(
            egui::pos2(rect.left(), rect.top() + width),
            egui::pos2(rect.left() + width, rect.bottom() - width),
        ),
        egui::Rect::from_min_max(
            egui::pos2(rect.right() - width, rect.top() + width),
            egui::pos2(rect.right(), rect.bottom() - width),
        ),
    ];
    for band in bands {
        if band.is_positive() {
            painter.rect_filled(band, 0.0, color);
        }
    }
}

const FRAME_OUTLINE: f32 = 2.0;
const CANVAS_EDGE_SLACK: f32 = 0.75;

#[must_use]
pub(super) fn frame_outline_bands(
    screen: egui::Rect,
    strip: egui::Rect,
    count: usize,
    mark_edge: bool,
) -> [egui::Rect; 4] {
    if screen.width() <= FRAME_OUTLINE * 2.0 || screen.height() <= FRAME_OUTLINE * 2.0 {
        return [egui::Rect::NOTHING; 4];
    }
    let (left_min, left_max) = edge_span(
        on_column(strip, count, screen.left()),
        screen.left(),
        mark_edge,
        1.0,
    );
    let (right_min, right_max) = edge_span(
        on_column(strip, count, screen.right()),
        screen.right(),
        mark_edge,
        -1.0,
    );
    let (top_min, top_max) = edge_span(on_row(strip, screen.top()), screen.top(), mark_edge, 1.0);
    let (bottom_min, bottom_max) = edge_span(
        on_row(strip, screen.bottom()),
        screen.bottom(),
        mark_edge,
        -1.0,
    );
    [
        egui::Rect::from_min_max(
            egui::pos2(left_min, top_min),
            egui::pos2(right_max, top_max),
        ),
        egui::Rect::from_min_max(
            egui::pos2(left_min, bottom_min),
            egui::pos2(right_max, bottom_max),
        ),
        egui::Rect::from_min_max(
            egui::pos2(left_min, top_max),
            egui::pos2(left_max, bottom_min),
        ),
        egui::Rect::from_min_max(
            egui::pos2(right_min, top_max),
            egui::pos2(right_max, bottom_min),
        ),
    ]
}

pub(super) fn paint_frame_outline(
    painter: &egui::Painter,
    screen: egui::Rect,
    strip: egui::Rect,
    count: usize,
    clip: egui::Rect,
    color: egui::Color32,
    mark_edge: bool,
) {
    for band in frame_outline_bands(screen, strip, count, mark_edge) {
        let band = band.intersect(clip);
        if band.is_positive() {
            painter.rect_filled(band, 0.0, color);
        }
    }
}

fn edge_span(on_grid: bool, at: f32, mark_edge: bool, into_frame: f32) -> (f32, f32) {
    let (thick, sign) = if on_grid {
        if !mark_edge {
            return (at, at);
        }
        (FRAME_OUTLINE * 0.5, -into_frame)
    } else {
        (FRAME_OUTLINE, into_frame)
    };
    let delta = thick * sign;
    if delta >= 0.0 {
        (at, at + delta)
    } else {
        (at + delta, at)
    }
}

fn on_column(strip: egui::Rect, count: usize, x: f32) -> bool {
    let canvas_w = strip.width() / count.max(1) as f32;
    if canvas_w <= f32::EPSILON {
        return false;
    }
    let n = (x - strip.min.x) / canvas_w;
    let nearest = n.round();
    (0.0..=count.max(1) as f32).contains(&nearest)
        && (n - nearest).abs() * canvas_w <= CANVAS_EDGE_SLACK
}

fn on_row(strip: egui::Rect, y: f32) -> bool {
    (y - strip.top()).abs() <= CANVAS_EDGE_SLACK || (y - strip.bottom()).abs() <= CANVAS_EDGE_SLACK
}

pub(super) fn paint_resize_handle(
    painter: &egui::Painter,
    center: egui::Pos2,
    size: f32,
    clip: egui::Rect,
) {
    let handle =
        egui::Rect::from_center_size(center, egui::vec2(size, size)).intersect(clip.shrink(1.0));
    if handle.width() < 2.0 || handle.height() < 2.0 {
        return;
    }
    painter.rect_filled(handle, 2.0, egui::Color32::WHITE);
    paint_frame(painter, handle, handle, 1.5, ACCENT);
}

pub(super) fn photo_screen(strip: egui::Rect, count: usize, frame: &Frame) -> egui::Rect {
    let Some(bounds) = photo_on_canvases(frame, count) else {
        return egui::Rect::NOTHING;
    };
    norm_rect(strip, count, bounds.x, bounds.y, bounds.w, bounds.h)
}

pub(super) fn paint_photo_border(
    painter: &egui::Painter,
    screen: egui::Rect,
    clip: egui::Rect,
    frame: &Frame,
    canvas_size: egui::Vec2,
) {
    let thickness = border_thickness(frame.border, canvas_size.x, canvas_size.y);
    if thickness <= 0.5 {
        return;
    }
    let color = frame.border_color;
    let painter = painter.with_clip_rect(clip);
    painter.rect_stroke(
        screen,
        0.0,
        egui::Stroke::new(
            thickness,
            egui::Color32::from_rgba_unmultiplied(color[0], color[1], color[2], color[3]),
        ),
        egui::StrokeKind::Inside,
    );
}

pub(super) fn paint_rotated_photo(
    painter: &egui::Painter,
    strip: egui::Rect,
    count: usize,
    frame: &Frame,
    ratio: f32,
    clip: egui::Rect,
    texture: egui::TextureId,
) {
    let Some(photo) = frame.photo.as_ref() else {
        return;
    };
    let Some(fit) = cover_fit(frame, ratio) else {
        return;
    };
    let screen = frame_screen(strip, count, frame);
    let passes = [
        (
            clip.intersect(screen),
            egui::Color32::from_white_alpha(OUTSIDE_FRAME_ALPHA),
        ),
        (
            clip.intersect(photo_screen(strip, count, frame)),
            egui::Color32::WHITE,
        ),
    ];
    for (visible, tint) in passes {
        if !visible.is_positive() {
            continue;
        }
        let outline = [
            screen.left_top(),
            screen.right_top(),
            screen.right_bottom(),
            screen.left_bottom(),
        ];
        let stamps: Vec<Stamp> = outline
            .into_iter()
            .map(|pos| Stamp {
                pos,
                uv: frame_photo_uv((strip, count, ratio), frame, fit, photo, pos, false),
            })
            .collect();
        let stamps = clip_stamps(&stamps, visible);
        if stamps.len() >= 3 {
            let mut mesh = egui::Mesh::with_texture(texture);
            for stamp in &stamps {
                mesh.vertices.push(egui::epaint::Vertex {
                    pos: stamp.pos,
                    uv: stamp.uv,
                    color: tint,
                });
            }
            let last = stamps.len() as u32;
            for index in 1..last - 1 {
                mesh.add_triangle(0, index, index + 1);
            }
            painter.add(egui::Shape::mesh(mesh));
        }
    }
}

fn frame_photo_uv(
    (strip, count, ratio): (egui::Rect, usize, f32),
    frame: &Frame,
    fit: CoverFit,
    photo: &FramePhoto,
    pos: egui::Pos2,
    unspin: bool,
) -> egui::Pos2 {
    let (mut x, mut y) = screen_to_norm(strip, count, pos);
    if unspin {
        (x, y) = frame_local(frame, ratio, x, y);
    }
    let (local_x, local_y) = photo_local(frame, ratio, x, y);
    map_photo_uv(fit, photo, local_x, local_y)
}

fn map_photo_uv(fit: CoverFit, photo: &FramePhoto, local_x: f32, local_y: f32) -> egui::Pos2 {
    let u = if fit.w.abs() <= 1.0e-6 {
        0.0
    } else {
        (local_x - fit.x) / fit.w
    };
    let v = if fit.h.abs() <= 1.0e-6 {
        0.0
    } else {
        (local_y - fit.y) / fit.h
    };
    let u = if photo.flip_x { 1.0 - u } else { u };
    let v = if photo.flip_y { 1.0 - v } else { v };
    egui::pos2(
        photo.crop.x + u * photo.crop.w,
        photo.crop.y + v * photo.crop.h,
    )
}

pub(super) fn crop_uv(crop: Crop, flip_x: bool, flip_y: bool) -> egui::Rect {
    let (u0, u1) = if flip_x {
        (crop.x + crop.w, crop.x)
    } else {
        (crop.x, crop.x + crop.w)
    };
    let (v0, v1) = if flip_y {
        (crop.y + crop.h, crop.y)
    } else {
        (crop.y, crop.y + crop.h)
    };
    egui::Rect::from_min_max(egui::pos2(u0, v0), egui::pos2(u1, v1))
}

#[derive(Clone, Copy)]
struct Stamp {
    pos: egui::Pos2,
    uv: egui::Pos2,
}

fn clip_stamps(poly: &[Stamp], clip: egui::Rect) -> Vec<Stamp> {
    let poly = clip_stamp_edge(poly, clip.left(), true, true);
    let poly = clip_stamp_edge(&poly, clip.right(), true, false);
    let poly = clip_stamp_edge(&poly, clip.top(), false, true);
    clip_stamp_edge(&poly, clip.bottom(), false, false)
}

fn clip_stamp_edge(input: &[Stamp], edge: f32, vertical: bool, keep_greater: bool) -> Vec<Stamp> {
    let inside = |stamp: &Stamp| {
        let value = if vertical { stamp.pos.x } else { stamp.pos.y };
        if keep_greater {
            value >= edge - 0.01
        } else {
            value <= edge + 0.01
        }
    };
    let mut output = Vec::new();
    if input.is_empty() {
        return output;
    }
    let mut previous_index = input.len() - 1;
    for index in 0..input.len() {
        let previous = input[previous_index];
        let current = input[index];
        let previous_in = inside(&previous);
        let current_in = inside(&current);
        if current_in {
            if !previous_in {
                output.push(stamp_cross(previous, current, edge, vertical));
            }
            output.push(current);
        } else if previous_in {
            output.push(stamp_cross(previous, current, edge, vertical));
        }
        previous_index = index;
    }
    output
}

fn stamp_cross(from: Stamp, to: Stamp, edge: f32, vertical: bool) -> Stamp {
    let (start, end) = if vertical {
        (from.pos.x, to.pos.x)
    } else {
        (from.pos.y, to.pos.y)
    };
    let delta = end - start;
    let t = if delta.abs() < 1.0e-6 {
        0.0
    } else {
        ((edge - start) / delta).clamp(0.0, 1.0)
    };
    Stamp {
        pos: from.pos + (to.pos - from.pos) * t,
        uv: egui::pos2(
            from.uv.x + (to.uv.x - from.uv.x) * t,
            from.uv.y + (to.uv.y - from.uv.y) * t,
        ),
    }
}

pub(super) fn rotate_handle_geometry(screen: egui::Rect, angle: f32) -> (egui::Pos2, egui::Pos2) {
    let center = screen.center();
    let (sin, cos) = angle.sin_cos();
    let dir = egui::vec2(sin, -cos);
    let half_w = screen.width() * 0.5;
    let half_h = screen.height() * 0.5;
    let along_x = if dir.x.abs() < 1.0e-4 {
        f32::INFINITY
    } else {
        half_w / dir.x.abs()
    };
    let along_y = if dir.y.abs() < 1.0e-4 {
        f32::INFINITY
    } else {
        half_h / dir.y.abs()
    };
    let edge = center + dir * along_x.min(along_y);
    (edge, edge + dir * 28.0)
}

pub(super) fn rotate_handle_hit(screen: egui::Rect, angle: f32, pos: egui::Pos2) -> bool {
    let (_, handle) = rotate_handle_geometry(screen, angle);
    handle.distance(pos) <= 16.0
}

pub(super) fn rotate_around(center: egui::Pos2, point: egui::Pos2, angle: f32) -> egui::Pos2 {
    let delta = point - center;
    let (sin, cos) = angle.sin_cos();
    center + egui::vec2(delta.x * cos - delta.y * sin, delta.x * sin + delta.y * cos)
}

pub(super) fn spun_points(rect: egui::Rect, angle: f32) -> [(Handle, egui::Pos2); 8] {
    let center = rect.center();
    handle_points(rect).map(|(handle, point)| (handle, rotate_around(center, point, angle)))
}

pub(super) fn spun_handle_at(rect: egui::Rect, angle: f32, pos: egui::Pos2) -> Option<Handle> {
    spun_points(rect, angle)
        .into_iter()
        .find(|(_, point)| handle_target(*point).contains(pos))
        .map(|(handle, _)| handle)
}

pub(super) fn frame_screen_corners(
    strip: egui::Rect,
    count: usize,
    frame: &Frame,
    ratio: f32,
) -> [egui::Pos2; 4] {
    let corners = [
        (frame.x, frame.y),
        (frame.x + frame.w, frame.y),
        (frame.x + frame.w, frame.y + frame.h),
        (frame.x, frame.y + frame.h),
    ];
    corners.map(|(x, y)| {
        let (world_x, world_y) = frame_world(frame, ratio, x, y);
        norm_pos(strip, count, world_x, world_y)
    })
}

fn norm_pos(strip: egui::Rect, count: usize, x: f32, y: f32) -> egui::Pos2 {
    let canvas_w = strip.width() / count.max(1) as f32;
    egui::pos2(strip.min.x + x * canvas_w, strip.min.y + y * strip.height())
}

pub(super) fn paint_spun_fill(
    painter: &egui::Painter,
    corners: &[egui::Pos2],
    clip: egui::Rect,
    color: egui::Color32,
) {
    let stamps: Vec<Stamp> = corners
        .iter()
        .map(|pos| Stamp {
            pos: *pos,
            uv: egui::Pos2::ZERO,
        })
        .collect();
    let clipped = clip_stamps(&stamps, clip);
    if clipped.len() < 3 {
        return;
    }
    let points: Vec<egui::Pos2> = clipped.iter().map(|stamp| stamp.pos).collect();
    painter.add(egui::Shape::convex_polygon(
        points,
        color,
        egui::Stroke::NONE,
    ));
}

pub(super) fn paint_spun_outline(
    painter: &egui::Painter,
    corners: &[egui::Pos2; 4],
    color: egui::Color32,
) {
    let stroke = egui::Stroke::new(FRAME_OUTLINE, color);
    for index in 0..4 {
        painter.line_segment([corners[index], corners[(index + 1) % 4]], stroke);
    }
}

pub(super) fn paint_spun_border(
    painter: &egui::Painter,
    corners: &[egui::Pos2; 4],
    thickness: f32,
    color: egui::Color32,
) {
    if thickness <= 0.5 {
        return;
    }
    let stroke = egui::Stroke::new(thickness, color);
    for index in 0..4 {
        painter.line_segment([corners[index], corners[(index + 1) % 4]], stroke);
    }
}

pub(super) fn paint_spun_photo(
    painter: &egui::Painter,
    strip: egui::Rect,
    count: usize,
    frame: &Frame,
    ratio: f32,
    clip: egui::Rect,
    texture: egui::TextureId,
) {
    let Some(photo) = frame.photo.as_ref() else {
        return;
    };
    let Some(fit) = cover_fit(frame, ratio) else {
        return;
    };
    let corners = frame_screen_corners(strip, count, frame, ratio);
    let passes = [
        (clip, egui::Color32::from_white_alpha(OUTSIDE_FRAME_ALPHA)),
        (clip.intersect(strip), egui::Color32::WHITE),
    ];
    for (visible, tint) in passes {
        if !visible.is_positive() {
            continue;
        }
        let stamps: Vec<Stamp> = corners
            .iter()
            .map(|pos| Stamp {
                pos: *pos,
                uv: frame_photo_uv((strip, count, ratio), frame, fit, photo, *pos, true),
            })
            .collect();
        let stamps = clip_stamps(&stamps, visible);
        if stamps.len() < 3 {
            continue;
        }
        let mut mesh = egui::Mesh::with_texture(texture);
        for stamp in &stamps {
            mesh.vertices.push(egui::epaint::Vertex {
                pos: stamp.pos,
                uv: stamp.uv,
                color: tint,
            });
        }
        let last = stamps.len() as u32;
        for index in 1..last - 1 {
            mesh.add_triangle(0, index, index + 1);
        }
        painter.add(egui::Shape::mesh(mesh));
    }
}

pub(super) fn paint_rotate_handle(painter: &egui::Painter, screen: egui::Rect, angle: f32) {
    let (edge, handle) = rotate_handle_geometry(screen, angle);
    painter.line_segment([edge, handle], egui::Stroke::new(2.0, ACCENT));
    painter.circle_filled(handle, 7.0, egui::Color32::WHITE);
    painter.circle_stroke(handle, 7.0, egui::Stroke::new(2.0, ACCENT));
}

pub(super) fn paint_clipped_image(
    painter: &egui::Painter,
    screen: egui::Rect,
    clip: egui::Rect,
    uv: egui::Rect,
    texture: egui::TextureId,
    tint: egui::Color32,
) {
    let visible = screen.intersect(clip);
    if !visible.is_positive() || screen.width() <= 0.0 || screen.height() <= 0.0 {
        return;
    }
    let sx = uv.width() / screen.width();
    let sy = uv.height() / screen.height();
    let clipped_uv = egui::Rect::from_min_max(
        egui::pos2(
            uv.min.x + (visible.min.x - screen.min.x) * sx,
            uv.min.y + (visible.min.y - screen.min.y) * sy,
        ),
        egui::pos2(
            uv.min.x + (visible.max.x - screen.min.x) * sx,
            uv.min.y + (visible.max.y - screen.min.y) * sy,
        ),
    );
    painter.image(texture, visible, clipped_uv, tint);
}

pub(super) fn texture_from_preview(
    ctx: &egui::Context,
    name: impl Into<String>,
    preview: &RgbaImage,
) -> egui::TextureHandle {
    let color = egui::ColorImage::from_rgba_unmultiplied(
        [preview.width() as usize, preview.height() as usize],
        preview.as_raw(),
    );
    ctx.load_texture(name, color, egui::TextureOptions::LINEAR)
}

pub(super) fn paint_loading(ui: &egui::Ui, screen: egui::Rect, clip: egui::Rect) {
    let center = screen.center();
    if !clip.contains(center) {
        return;
    }
    let spin = egui::Rect::from_center_size(center, egui::vec2(28.0, 28.0));
    egui::Spinner::new()
        .size(28.0)
        .color(ACCENT)
        .paint_at(ui, spin);
}

pub(super) fn next_editor_zoom(current: f32, scroll_y: f32) -> f32 {
    let next = (current * (scroll_y * EDITOR_ZOOM_SPEED).exp()).min(MAX_EDITOR_ZOOM);
    if next.is_finite() && next > 0.0 {
        next
    } else {
        current
    }
}

pub(super) fn zoom_strip_pan(
    strip_pan: egui::Vec2,
    size: egui::Vec2,
    new_size: egui::Vec2,
    pointer_in_bounds: egui::Vec2,
) -> egui::Vec2 {
    let fx = (pointer_in_bounds.x - strip_pan.x) / size.x.max(1.0);
    let fy = (pointer_in_bounds.y - strip_pan.y) / size.y.max(1.0);
    pointer_in_bounds - egui::vec2(fx * new_size.x, fy * new_size.y)
}

pub(super) fn grid_step(cells: i32) -> f32 {
    1.0 / cells.clamp(MIN_GRID_CELLS, MAX_GRID_CELLS) as f32
}

pub(super) fn paint_alignment_grid(
    painter: &egui::Painter,
    strip: egui::Rect,
    count: usize,
    clip: egui::Rect,
    cells: i32,
) {
    let count = count.max(1);
    let cells = cells.clamp(MIN_GRID_CELLS, MAX_GRID_CELLS);
    let canvas_w = strip.width() / count as f32;
    let divisions = cells as f32;
    let dark = egui::Stroke::new(1.0, egui::Color32::from_black_alpha(150));
    let light = egui::Stroke::new(1.0, egui::Color32::from_white_alpha(120));
    for index in 0..count {
        let canvas = egui::Rect::from_min_size(
            egui::pos2(strip.min.x + index as f32 * canvas_w, strip.min.y),
            egui::vec2(canvas_w, strip.height()),
        );
        let visible = canvas.intersect(clip);
        if !visible.is_positive() {
            continue;
        }
        let painter = painter.with_clip_rect(visible);
        let step_x = canvas.width() / divisions;
        let step_y = canvas.height() / divisions;
        for line in 0..=cells {
            let x = canvas.min.x + line as f32 * step_x;
            let y = canvas.min.y + line as f32 * step_y;
            let vertical = [egui::pos2(x, canvas.top()), egui::pos2(x, canvas.bottom())];
            let horizontal = [egui::pos2(canvas.left(), y), egui::pos2(canvas.right(), y)];
            painter.line_segment(vertical, dark);
            painter.line_segment(vertical, light);
            painter.line_segment(horizontal, dark);
            painter.line_segment(horizontal, light);
        }
    }
}

pub(super) fn editor_strip_size(
    bounds: egui::Rect,
    zoom: f32,
    ratio: f32,
    count: usize,
) -> egui::Vec2 {
    let fit_h = (bounds.height() - 36.0).max(120.0);
    let canvas_h = fit_h * zoom;
    let canvas_w = canvas_h * ratio;
    egui::vec2(canvas_w * count.max(1) as f32, canvas_h)
}

pub(super) fn fit_editor_zoom(bounds: egui::Rect, ratio: f32, count: usize) -> f32 {
    let pad = 36.0;
    let fit_h = (bounds.height() - pad).max(120.0);
    let avail_w = (bounds.width() - pad).max(1.0);
    let strip_w_at_1 = fit_h * ratio * count.max(1) as f32;
    let zoom_w = avail_w / strip_w_at_1.max(1.0);
    zoom_w.min(DEFAULT_EDITOR_ZOOM)
}

pub(super) fn screen_to_norm(strip: egui::Rect, count: usize, pos: egui::Pos2) -> (f32, f32) {
    let canvas_w = strip.width() / count.max(1) as f32;
    let x = (pos.x - strip.min.x) / canvas_w.max(1.0);
    let y = (pos.y - strip.min.y) / strip.height().max(1.0);
    (x, y)
}

pub(super) fn norm_rect(
    strip: egui::Rect,
    count: usize,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) -> egui::Rect {
    let canvas_w = strip.width() / count.max(1) as f32;
    egui::Rect::from_min_max(
        egui::pos2(strip.min.x + x * canvas_w, strip.min.y + y * strip.height()),
        egui::pos2(
            strip.min.x + (x + w) * canvas_w,
            strip.min.y + (y + h) * strip.height(),
        ),
    )
}

pub(super) fn frame_screen(strip: egui::Rect, count: usize, frame: &Frame) -> egui::Rect {
    norm_rect(strip, count, frame.x, frame.y, frame.w, frame.h)
}

pub(super) fn handle_points(rect: egui::Rect) -> [(Handle, egui::Pos2); 8] {
    let center = rect.center();
    [
        (Handle::Nw, rect.left_top()),
        (Handle::Ne, rect.right_top()),
        (Handle::Sw, rect.left_bottom()),
        (Handle::Se, rect.right_bottom()),
        (Handle::N, egui::pos2(center.x, rect.top())),
        (Handle::S, egui::pos2(center.x, rect.bottom())),
        (Handle::W, egui::pos2(rect.left(), center.y)),
        (Handle::E, egui::pos2(rect.right(), center.y)),
    ]
}

pub(super) fn handle_target(point: egui::Pos2) -> egui::Rect {
    egui::Rect::from_center_size(point, egui::vec2(20.0, 20.0))
}

pub(super) fn crop_handle_target(point: egui::Pos2) -> egui::Rect {
    egui::Rect::from_center_size(
        point,
        egui::vec2(CROP_HANDLE_HIT * 2.0, CROP_HANDLE_HIT * 2.0),
    )
}

pub(super) fn crop_handle_at(rect: egui::Rect, pos: egui::Pos2) -> Option<Handle> {
    handle_points(rect)
        .into_iter()
        .find(|(_, point)| crop_handle_target(*point).contains(pos))
        .map(|(handle, _)| handle)
}

pub(super) fn cursor_for(handle: Handle) -> egui::CursorIcon {
    match handle {
        Handle::N | Handle::S => egui::CursorIcon::ResizeVertical,
        Handle::E | Handle::W => egui::CursorIcon::ResizeHorizontal,
        Handle::Ne | Handle::Sw => egui::CursorIcon::ResizeNeSw,
        Handle::Nw | Handle::Se => egui::CursorIcon::ResizeNwSe,
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui;

    use super::{
        editor_strip_size, fit_editor_zoom, frame_outline_bands, next_editor_zoom, zoom_strip_pan,
    };

    fn strip() -> egui::Rect {
        egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(300.0, 400.0))
    }

    #[test]
    fn editor_zoom_out_has_no_floor_and_fits_wide_strips() {
        let zoomed_out = next_editor_zoom(0.25, -500.0);
        assert!(zoomed_out > 0.0 && zoomed_out < 0.05);

        let tiny = next_editor_zoom(zoomed_out, -2000.0);
        assert!(tiny > 0.0 && tiny < zoomed_out);

        let back_in = next_editor_zoom(tiny, 2000.0);
        assert!(back_in > tiny);

        // Extreme negative scroll must not underflow zoom to zero.
        let safe = next_editor_zoom(0.25, -1_000_000.0);
        assert!(safe.is_finite() && safe > 0.0);

        let bounds = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(600.0, 700.0));
        let fit = fit_editor_zoom(bounds, 1.0, 10);
        assert!(fit > 0.0 && fit < 0.25);
    }

    #[test]
    fn zoom_strip_pan_keeps_the_pointer_on_the_same_content_when_size_matches() {
        let bounds = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(900.0, 700.0));
        let zoom = 0.7;
        let size = editor_strip_size(bounds, zoom, 0.8, 5);
        let pan = (bounds.size() - size) * 0.5;
        let pointer = egui::vec2(200.0, 300.0);
        let new_size = editor_strip_size(bounds, 1.2, 0.8, 5);
        let new_pan = zoom_strip_pan(pan, size, new_size, pointer);
        let before = (pointer - pan) / size;
        let after = (pointer - new_pan) / new_size;
        assert!((before.x - after.x).abs() < 1.0e-4);
        assert!((before.y - after.y).abs() < 1.0e-4);
        let stale = (pointer - new_pan) / size;
        assert!((stale.x - before.x).abs() > 0.05);
    }

    #[test]
    fn zoom_strip_pan_does_not_snap_edge_when_pointer_is_outside_strip() {
        let bounds = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(900.0, 700.0));
        let size = editor_strip_size(bounds, 0.7, 0.8, 5);
        // Strip panned up above the cursor.
        let pan = egui::vec2(100.0, -200.0);
        let pointer = egui::vec2(250.0, 500.0);
        for target_zoom in [0.6, 0.8] {
            let new_size = editor_strip_size(bounds, target_zoom, 0.8, 5);
            let new_pan = zoom_strip_pan(pan, size, new_size, pointer);
            let before = (pointer - pan) / size;
            let after = (pointer - new_pan) / new_size;
            assert!((before.x - after.x).abs() < 1.0e-4);
            assert!((before.y - after.y).abs() < 1.0e-4);
            let strip_bottom = new_pan.y + new_size.y;
            assert!(strip_bottom < pointer.y);
        }
    }

    fn canvas(index: usize) -> egui::Rect {
        let strip = strip();
        egui::Rect::from_min_size(
            egui::pos2(strip.min.x + index as f32 * 100.0, strip.min.y),
            egui::vec2(100.0, strip.height()),
        )
    }

    fn covers(band: egui::Rect, canvas: egui::Rect) -> bool {
        let overlap = band.intersect(canvas);
        overlap.width() > 0.01 && overlap.height() > 0.01
    }

    #[test]
    fn canvas_sized_frame_does_not_cover_its_canvas() {
        let strip = strip();
        let screen = canvas(0);
        for mark_edge in [false, true] {
            for band in frame_outline_bands(screen, strip, 3, mark_edge) {
                assert!(!covers(band, screen));
            }
        }
        for band in frame_outline_bands(screen, strip, 3, false) {
            assert!(!covers(band, canvas(1)));
            assert!(!covers(band, canvas(2)));
        }
    }

    #[test]
    fn selected_canvas_edge_sits_on_the_divider() {
        let screen = canvas(0);
        let right = frame_outline_bands(screen, strip(), 3, true)[3];
        assert!(right.is_positive());
        assert!(right.left() >= screen.right() - 0.01);
        assert!((right.right() - screen.right() - 1.0).abs() < 0.01);
    }

    #[test]
    fn inset_frame_outline_stays_on_the_frame() {
        let screen = egui::Rect::from_min_size(egui::pos2(40.0, 60.0), egui::vec2(40.0, 80.0));
        let bands = frame_outline_bands(screen, strip(), 3, false);
        assert!(bands.iter().all(egui::Rect::is_positive));
        for band in bands {
            assert!(band.left() >= screen.left() - 0.01);
            assert!(band.right() <= screen.right() + 0.01);
            assert!(band.top() >= screen.top() - 0.01);
            assert!(band.bottom() <= screen.bottom() + 0.01);
        }
    }
}
