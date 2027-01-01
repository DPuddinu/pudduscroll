mod export;
mod frames;

use eframe::egui;

use super::draw::{
    StripPass, frame_screen, paint_alignment_grid, paint_frame, paint_resize_handle,
    paint_rotate_handle, rotate_around, rotate_handle_geometry, spun_points,
};
use super::{ACCENT, CANVAS_BG, Drag, PudduScrollApp};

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
            Some(Drag::MoveFrame { id, .. }) => Some(id),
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

pub(super) fn canvas_screen(strip: egui::Rect, count: usize, index: usize) -> egui::Rect {
    let canvas_w = strip.width() / count.max(1) as f32;
    egui::Rect::from_min_size(
        egui::pos2(strip.min.x + index as f32 * canvas_w, strip.min.y),
        egui::vec2(canvas_w, strip.height()),
    )
}
