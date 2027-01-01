use eframe::egui;
use pudduscroll_core::{CoverFit, Frame, FramePhoto, cover_fit, frame_local, photo_local};

use super::geometry::{frame_screen, frame_screen_corners, photo_screen, screen_to_norm};
use crate::ui::OUTSIDE_FRAME_ALPHA;

#[derive(Clone, Copy)]
pub(in crate::ui) struct StripPass {
    pub(in crate::ui) rect: egui::Rect,
    pub(in crate::ui) clip: egui::Rect,
    pub(in crate::ui) count: usize,
    pub(in crate::ui) ratio: f32,
}

pub(in crate::ui) fn paint_rotated_photo(
    painter: &egui::Painter,
    pass: StripPass,
    frame: &Frame,
    texture: egui::TextureId,
    show_overhang: bool,
) {
    let StripPass {
        rect: strip,
        clip,
        count,
        ratio,
    } = pass;
    let Some(photo) = frame.photo.as_ref() else {
        return;
    };
    let Some(fit) = cover_fit(frame, ratio) else {
        return;
    };
    let screen = frame_screen(strip, count, frame);
    let passes = [
        (
            if show_overhang {
                clip.intersect(screen)
            } else {
                egui::Rect::NOTHING
            },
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

pub(in crate::ui) fn paint_spun_fill(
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

pub(in crate::ui) fn paint_spun_photo(
    painter: &egui::Painter,
    pass: StripPass,
    frame: &Frame,
    texture: egui::TextureId,
    show_overhang: bool,
) {
    let StripPass {
        rect: strip,
        clip,
        count,
        ratio,
    } = pass;
    let Some(photo) = frame.photo.as_ref() else {
        return;
    };
    let Some(fit) = cover_fit(frame, ratio) else {
        return;
    };
    let corners = frame_screen_corners(strip, count, frame, ratio);
    let passes = [
        (
            if show_overhang {
                clip
            } else {
                egui::Rect::NOTHING
            },
            egui::Color32::from_white_alpha(OUTSIDE_FRAME_ALPHA),
        ),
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

pub(in crate::ui) fn paint_clipped_image(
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
