use eframe::egui;
use pudduscroll_core::{Frame, border_thickness, cover_fit};

use super::draw::{
    crop_uv, frame_screen, frame_screen_corners, norm_rect, paint_alignment_grid,
    paint_clipped_image, paint_frame, paint_frame_outline, paint_loading, paint_photo_border,
    paint_plus, paint_resize_handle, paint_rotate_handle, paint_rotated_photo, paint_spun_border,
    paint_spun_fill, paint_spun_outline, paint_spun_photo, photo_screen, rotate_around,
    rotate_handle_geometry, spun_points,
};
use super::{ACCENT, CANVAS_BG, OUTSIDE_FRAME_ALPHA, PudduScrollApp, Route};

#[derive(Clone, Copy)]
struct StripPass {
    rect: egui::Rect,
    clip: egui::Rect,
    count: usize,
    ratio: f32,
}

impl PudduScrollApp {
    pub(super) fn draw_strip(
        &mut self,
        ui: &mut egui::Ui,
        painter: &egui::Painter,
        rect: egui::Rect,
        clip: egui::Rect,
    ) {
        let Some((ratio, count)) = self.metrics() else {
            return;
        };
        let pass = StripPass {
            rect,
            clip,
            count,
            ratio,
        };
        let mut ordered = self
            .layout()
            .map(|layout| layout.frames.clone())
            .unwrap_or_default();
        let moving_id = match self.drag {
            Some(super::Drag::MoveFrame { id, .. }) => Some(id),
            _ => None,
        };
        ordered.sort_by_key(|frame| (moving_id == Some(frame.id), frame.z));
        self.paint_canvases(painter, rect, clip, count);
        let session_id = self.crop_session.as_ref().map(|session| session.id);
        for frame in &ordered {
            if session_id != Some(frame.id) {
                self.paint_frame_content(painter, pass, frame);
            }
        }
        if self.show_grid {
            paint_alignment_grid(painter, rect, count, clip, self.grid_cells());
        }
        paint_dividers(painter, rect, clip, count);
        for frame in &ordered {
            if session_id != Some(frame.id) {
                self.paint_frame_chrome(ui, painter, pass, frame);
            }
        }
        if self.crop_session.is_some() {
            self.paint_session_crop(painter, rect, clip);
        }
        self.paint_active_canvas(painter, rect, clip, count);
    }

    fn paint_canvases(
        &self,
        painter: &egui::Painter,
        rect: egui::Rect,
        clip: egui::Rect,
        count: usize,
    ) {
        let active = self.active_canvas.filter(|index| *index < count);
        for index in 0..count {
            let canvas = canvas_screen(rect, count, index);
            let visible = canvas.intersect(clip);
            if !visible.is_positive() {
                continue;
            }
            painter.rect_filled(visible, 0.0, CANVAS_BG);
            let label_pos = canvas.left_top() + egui::vec2(8.0, 6.0);
            if Some(index) != active && visible.contains(label_pos) {
                painter.text(
                    label_pos,
                    egui::Align2::LEFT_TOP,
                    format!("{}", index + 1),
                    egui::FontId::proportional(13.0),
                    egui::Color32::from_black_alpha(110),
                );
            }
        }
    }

    fn paint_frame_content(&self, painter: &egui::Painter, pass: StripPass, frame: &Frame) {
        let StripPass {
            rect,
            clip,
            count,
            ratio,
        } = pass;
        let screen = frame_screen(rect, count, frame);
        let canvas_w = rect.width() / count.max(1) as f32;
        let corners = (frame.rotation.abs() > 1.0e-4)
            .then(|| frame_screen_corners(rect, count, frame, ratio));
        if frame.photo.is_none() {
            paint_empty_frame_fill(painter, screen, rect, clip, corners.as_ref());
            return;
        }
        let Some(photo) = &frame.photo else {
            return;
        };
        let Some(asset) = self.assets.get(&frame.id) else {
            return;
        };
        let Some(fit) = cover_fit(frame, ratio) else {
            return;
        };
        if let Some(corners) = corners {
            paint_spun_photo(painter, rect, count, frame, ratio, clip, asset.texture.id());
            let color = frame.border_color;
            paint_spun_border(
                painter,
                &corners,
                border_thickness(frame.border, canvas_w, rect.height()),
                egui::Color32::from_rgba_unmultiplied(color[0], color[1], color[2], color[3]),
            );
            return;
        }
        if photo.rotation.abs() > 1.0e-4 {
            paint_rotated_photo(painter, rect, count, frame, ratio, clip, asset.texture.id());
        } else {
            let cover = norm_rect(rect, count, fit.x, fit.y, fit.w, fit.h);
            let uv = crop_uv(photo.crop, photo.flip_x, photo.flip_y);
            let faded = egui::Color32::from_white_alpha(OUTSIDE_FRAME_ALPHA);
            paint_clipped_image(
                painter,
                cover,
                clip.intersect(screen),
                uv,
                asset.texture.id(),
                faded,
            );
            paint_clipped_image(
                painter,
                cover,
                clip.intersect(photo_screen(rect, count, frame)),
                uv,
                asset.texture.id(),
                egui::Color32::WHITE,
            );
        }
        paint_photo_border(
            painter,
            screen,
            clip,
            frame,
            egui::vec2(canvas_w, rect.height()),
        );
    }

    fn paint_frame_chrome(
        &mut self,
        ui: &mut egui::Ui,
        painter: &egui::Painter,
        pass: StripPass,
        frame: &Frame,
    ) {
        let screen = frame_screen(pass.rect, pass.count, frame);
        let shown = frame.photo.is_some() && self.assets.contains_key(&frame.id);
        let corners = (frame.rotation.abs() > 1.0e-4)
            .then(|| frame_screen_corners(pass.rect, pass.count, frame, pass.ratio));
        paint_frame_selection_outline(
            painter,
            screen,
            pass,
            corners.as_ref(),
            shown,
            self.selected == Some(frame.id),
        );
        let loading_here = matches!(
            self.route,
            Route::Carousel(carousel_id) if self.loading.contains_key(&(carousel_id, frame.id))
        );
        if loading_here {
            paint_loading(ui, screen, pass.clip);
        } else if frame.photo.is_none() && matches!(self.route, Route::Carousel(_)) {
            let center = screen.center();
            let radius = 16.0;
            let hit = egui::Rect::from_center_size(center, egui::vec2(radius * 2.0, radius * 2.0));
            self.plus_rects.push((frame.id, hit));
            paint_plus(painter, center, radius);
            let response = ui.allocate_rect(hit, egui::Sense::click());
            self.remember(format!("plus-{}", frame.id.0), response.rect);
            if response.clicked() {
                let id = frame.id;
                self.fill_frame(ui.ctx(), id);
            }
        }
    }

    pub(super) fn paint_frame_handles(
        &self,
        painter: &egui::Painter,
        strip: egui::Rect,
        clip: egui::Rect,
    ) {
        if self.crop_session.is_some() || !self.edit_frame {
            return;
        }
        let Some(id) = self.selected else {
            return;
        };
        let Some((_, count)) = self.metrics() else {
            return;
        };
        let Some(frame) = self.layout().and_then(|layout| layout.frame(id)) else {
            return;
        };
        let screen = frame_screen(strip, count, frame);
        let pad = screen.width().max(screen.height());
        if !screen.expand(pad).intersects(clip.expand(24.0)) {
            return;
        }
        let painter = painter.with_clip_rect(clip);
        for (_, pos) in spun_points(screen, frame.rotation) {
            paint_resize_handle(&painter, pos, 9.0, clip);
        }
    }

    pub(super) fn paint_rotate_handle(
        &self,
        painter: &egui::Painter,
        strip: egui::Rect,
        clip: egui::Rect,
    ) {
        if self.crop_session.is_some() || (!self.free_rotate && !self.frame_rotate) {
            return;
        }
        let Some(id) = self.selected else {
            return;
        };
        let Some((_, count)) = self.metrics() else {
            return;
        };
        let Some(frame) = self.layout().and_then(|layout| layout.frame(id)) else {
            return;
        };
        let screen = frame_screen(strip, count, frame);
        let painter = painter.with_clip_rect(clip);
        if self.frame_rotate {
            let (edge, handle) = rotate_handle_geometry(screen, 0.0);
            let center = screen.center();
            let edge = rotate_around(center, edge, frame.rotation);
            let handle = rotate_around(center, handle, frame.rotation);
            painter.line_segment([edge, handle], egui::Stroke::new(2.0, ACCENT));
            painter.circle_filled(handle, 7.0, egui::Color32::WHITE);
            painter.circle_stroke(handle, 7.0, egui::Stroke::new(2.0, ACCENT));
        }
        if self.free_rotate
            && let Some(photo) = frame.photo.as_ref()
        {
            paint_rotate_handle(&painter, screen, photo.rotation);
        }
    }

    fn paint_active_canvas(
        &self,
        painter: &egui::Painter,
        rect: egui::Rect,
        clip: egui::Rect,
        count: usize,
    ) {
        let Some(index) = self.active_canvas.filter(|index| *index < count) else {
            return;
        };
        let canvas = canvas_screen(rect, count, index);
        paint_frame(painter, canvas, clip, 3.0, ACCENT);
        let badge = egui::Rect::from_min_size(
            canvas.left_top() + egui::vec2(8.0, 6.0),
            egui::vec2(28.0, 20.0),
        );
        if !canvas.intersect(clip).intersects(badge) {
            return;
        }
        painter.rect_filled(badge, 4.0, ACCENT);
        painter.text(
            badge.center(),
            egui::Align2::CENTER_CENTER,
            format!("{}", index + 1),
            egui::FontId::proportional(13.0),
            egui::Color32::BLACK,
        );
    }
}

fn paint_dividers(painter: &egui::Painter, rect: egui::Rect, clip: egui::Rect, count: usize) {
    let canvas_w = rect.width() / count.max(1) as f32;
    let y0 = rect.top().max(clip.top());
    let y1 = rect.bottom().min(clip.bottom());
    let stroke = egui::Stroke::new(2.0, egui::Color32::from_rgb(18, 18, 18));
    for index in 1..count {
        let x = rect.min.x + index as f32 * canvas_w;
        if x >= clip.left() && x <= clip.right() {
            painter.line_segment([egui::pos2(x, y0), egui::pos2(x, y1)], stroke);
        }
    }
}

fn paint_empty_frame_fill(
    painter: &egui::Painter,
    screen: egui::Rect,
    rect: egui::Rect,
    clip: egui::Rect,
    corners: Option<&[egui::Pos2; 4]>,
) {
    if let Some(corners) = corners {
        paint_spun_fill(painter, corners, clip, egui::Color32::from_black_alpha(16));
        return;
    }
    fill_outside(painter, screen, rect, clip);
    let visible = screen.intersect(rect).intersect(clip);
    if visible.is_positive() {
        painter.rect_filled(visible, 0.0, egui::Color32::from_black_alpha(16));
    }
}

fn paint_frame_selection_outline(
    painter: &egui::Painter,
    screen: egui::Rect,
    pass: StripPass,
    corners: Option<&[egui::Pos2; 4]>,
    shown: bool,
    selected: bool,
) {
    let idle = egui::Color32::from_rgb(42, 36, 30);
    if let Some(corners) = corners {
        if !shown {
            paint_spun_outline(painter, corners, idle);
        }
        if selected {
            paint_spun_outline(painter, corners, ACCENT);
        }
        return;
    }
    if !shown {
        paint_frame_outline(
            painter, screen, pass.rect, pass.count, pass.clip, idle, false,
        );
    }
    if selected {
        paint_frame_outline(
            painter, screen, pass.rect, pass.count, pass.clip, ACCENT, true,
        );
    }
}

pub(super) fn canvas_screen(strip: egui::Rect, count: usize, index: usize) -> egui::Rect {
    let canvas_w = strip.width() / count.max(1) as f32;
    egui::Rect::from_min_size(
        egui::pos2(strip.min.x + index as f32 * canvas_w, strip.min.y),
        egui::vec2(canvas_w, strip.height()),
    )
}

fn fill_outside(painter: &egui::Painter, screen: egui::Rect, strip: egui::Rect, clip: egui::Rect) {
    let visible = screen.intersect(clip);
    if !visible.is_positive() {
        return;
    }
    let color = egui::Color32::from_black_alpha(
        u8::try_from(u16::from(OUTSIDE_FRAME_ALPHA) * 16 / 255).unwrap_or(6),
    );
    let inside = visible.intersect(strip);
    if !inside.is_positive() {
        painter.rect_filled(visible, 0.0, color);
        return;
    }
    let bands = [
        egui::Rect::from_min_max(
            visible.left_top(),
            egui::pos2(visible.right(), inside.top()),
        ),
        egui::Rect::from_min_max(
            egui::pos2(visible.left(), inside.bottom()),
            visible.right_bottom(),
        ),
        egui::Rect::from_min_max(
            egui::pos2(visible.left(), inside.top()),
            egui::pos2(inside.left(), inside.bottom()),
        ),
        egui::Rect::from_min_max(
            egui::pos2(inside.right(), inside.top()),
            egui::pos2(visible.right(), inside.bottom()),
        ),
    ];
    for band in bands {
        if band.is_positive() {
            painter.rect_filled(band, 0.0, color);
        }
    }
}
