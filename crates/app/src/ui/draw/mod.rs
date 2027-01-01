mod crop;
mod geometry;
mod mesh;
mod outline;
#[cfg(test)]
mod tests;

use eframe::egui;
use image::RgbaImage;
use image::imageops::overlay;
use pudduscroll_core::{FrameImages, Layout, render_layout};

pub(super) use super::chrome::{
    Glyph, apply_rail_drag, apply_style, icon_button, paint_glyph, rail_pane_heights,
    rail_splitter, rail_weights_from, section_scroll, short_name,
};
pub(super) use crop::{
    crop_to_screen, crop_unchanged, crop_uv, full_image_screen, image_to_norm, paint_crop_veil,
};
pub(super) use geometry::{
    crop_handle_at, cursor_for, editor_strip_size, fit_editor_zoom, frame_screen,
    frame_screen_corners, handle_points, next_editor_zoom, norm_rect, photo_screen, rotate_around,
    rotate_handle_geometry, rotate_handle_hit, screen_to_norm, spun_handle_at, spun_points,
    zoom_strip_pan,
};
pub(super) use mesh::{
    StripPass, paint_clipped_image, paint_rotated_photo, paint_spun_fill, paint_spun_photo,
};
pub(super) use outline::{
    paint_frame, paint_frame_outline, paint_photo_border, paint_resize_handle, paint_rotate_handle,
    paint_spun_border, paint_spun_outline,
};

use super::{ACCENT, HAIRLINE, MAX_GRID_CELLS, MIN_GRID_CELLS, PANEL, PLUS_FILL};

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
