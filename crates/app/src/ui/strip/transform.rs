use eframe::egui;
use pudduscroll_core::{
    FrameId, FrameRect, Handle, frame_local, frame_rotation_from_pointer, pan_for_origin,
    photo_local, resize_frame, rotation_from_pointer, snap_edited_frame_resize, snap_frame,
    unrotate_about,
};

use crate::ui::draw::{grid_step, screen_to_norm};
use crate::ui::{Drag, PudduScrollApp};

impl PudduScrollApp {
    pub(in crate::ui) fn snap_released_frame(&mut self, id: FrameId) {
        let Some(frame) = self.layout().and_then(|layout| layout.frame(id)).cloned() else {
            return;
        };
        let (x, y) = snap_frame(&frame, grid_step(self.grid_cells()));
        if let Some(layout) = self.layout_mut() {
            layout.set_frame_rect(id, x, y, frame.w, frame.h);
        }
    }

    pub(in crate::ui) fn snap_released_resize(&mut self, id: FrameId, handle: Handle) {
        let Some(frame) = self.layout().and_then(|layout| layout.frame(id)).cloned() else {
            return;
        };
        let (x, y, w, h) = snap_edited_frame_resize(
            handle,
            frame.x,
            frame.y,
            frame.w,
            frame.h,
            grid_step(self.grid_cells()),
        );
        if let Some(layout) = self.layout_mut() {
            layout.set_frame_rect(id, x, y, w, h);
        }
    }

    pub(in crate::ui) fn begin_drag(&mut self, rect: egui::Rect, pos: egui::Pos2) {
        if let Some(drag) = self.gesture_at(rect, pos) {
            self.begin_history_drag();
            self.selected = Some(drag.id());
            self.drag = Some(drag);
            return;
        }
        let count = self.metrics().map_or(1, |(_, count)| count);
        let (nx, ny) = screen_to_norm(rect, count, pos);
        if let Some(id) = self.layout().and_then(|layout| layout.frame_at(nx, ny)) {
            self.selected = Some(id);
        } else {
            self.clear_frame_selection();
        }
    }

    pub(super) fn clear_frame_selection(&mut self) {
        self.selected = None;
        self.edit_frame = false;
        self.free_rotate = false;
        self.frame_rotate = false;
        self.drag = None;
    }

    pub(in crate::ui) fn update_drag(&mut self, rect: egui::Rect, pos: egui::Pos2) {
        let Some((ratio, count)) = self.metrics() else {
            return;
        };
        let (nx, ny) = screen_to_norm(rect, count, pos);
        match self.drag {
            Some(Drag::MoveFrame { id, grab_x, grab_y }) => {
                let Some(frame) = self.layout().and_then(|layout| layout.frame(id)).cloned() else {
                    return;
                };
                if let Some(layout) = self.layout_mut() {
                    layout.set_frame_rect(id, nx - grab_x, ny - grab_y, frame.w, frame.h);
                }
                self.active_canvas = self.canvas_under_frame(id);
            }
            Some(Drag::ResizeFrame {
                id,
                handle,
                x,
                y,
                w,
                h,
            }) => {
                let lock = matches!(handle, Handle::Ne | Handle::Nw | Handle::Se | Handle::Sw);
                let rotation = self
                    .layout()
                    .and_then(|layout| layout.frame(id))
                    .map_or(0.0, |frame| frame.rotation);
                let center_x = x + w * 0.5;
                let center_y = y + h * 0.5;
                let (lx, ly) = unrotate_about(center_x, center_y, rotation, ratio, nx, ny);
                let resized = resize_frame(FrameRect { x, y, w, h }, handle, lx, ly, lock);
                if let Some(layout) = self.layout_mut() {
                    layout.set_frame_rect(id, resized.x, resized.y, resized.w, resized.h);
                }
                self.active_canvas = self.canvas_under_frame(id);
            }
            Some(Drag::Pan { id, grab_x, grab_y }) => {
                let Some(frame) = self.layout().and_then(|layout| layout.frame(id)).cloned() else {
                    return;
                };
                let (fx, fy) = frame_local(&frame, ratio, nx, ny);
                let (local_x, local_y) = photo_local(&frame, ratio, fx, fy);
                let (pan_x, pan_y) =
                    pan_for_origin(&frame, ratio, local_x - grab_x, local_y - grab_y);
                if let Some(layout) = self.layout_mut() {
                    layout.set_pan(id, pan_x, pan_y);
                }
            }
            Some(Drag::Rotate { id }) => {
                let Some(frame) = self.layout().and_then(|layout| layout.frame(id)).cloned() else {
                    return;
                };
                let angle = rotation_from_pointer(&frame, ratio, nx, ny);
                if let Some(layout) = self.layout_mut() {
                    layout.set_rotation(id, angle);
                }
            }
            Some(Drag::RotateFrame { id }) => {
                let Some(frame) = self.layout().and_then(|layout| layout.frame(id)).cloned() else {
                    return;
                };
                let angle = frame_rotation_from_pointer(&frame, ratio, nx, ny);
                if let Some(layout) = self.layout_mut() {
                    layout.set_frame_rotation(id, angle);
                }
                self.active_canvas = self.canvas_under_frame(id);
            }
            None => {}
        }
    }
}
