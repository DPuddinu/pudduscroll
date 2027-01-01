use eframe::egui;
use pudduscroll_core::{FrameId, Layout, canvas_at, cover_fit, frame_local, photo_local};

use crate::ui::draw::{
    cursor_for, frame_screen, rotate_around, rotate_handle_geometry, rotate_handle_hit,
    screen_to_norm, spun_handle_at,
};
use crate::ui::{Drag, PudduScrollApp};

impl PudduScrollApp {
    pub(in crate::ui) fn hits_frame_or_handle(&self, rect: egui::Rect, pos: egui::Pos2) -> bool {
        if self.plus_hit(pos) || self.gesture_at(rect, pos).is_some() {
            return true;
        }
        let count = self.metrics().map_or(1, |(_, count)| count);
        let (nx, ny) = screen_to_norm(rect, count, pos);
        self.layout()
            .and_then(|layout| layout.frame_at(nx, ny))
            .is_some()
    }

    pub(in crate::ui) fn plus_hit(&self, pos: egui::Pos2) -> bool {
        self.plus_rects.iter().any(|(_, rect)| rect.contains(pos))
    }

    fn selected_handle_gesture(
        &self,
        layout: &Layout,
        rect: egui::Rect,
        pos: egui::Pos2,
    ) -> Option<Drag> {
        let id = self.selected?;
        let frame = layout.frame(id)?;
        let screen = frame_screen(rect, layout.canvas_count, frame);
        if self.edit_frame
            && let Some(handle) = spun_handle_at(screen, frame.rotation, pos)
        {
            return Some(Drag::ResizeFrame {
                id,
                handle,
                x: frame.x,
                y: frame.y,
                w: frame.w,
                h: frame.h,
            });
        }
        if self.crop_session.is_some() {
            return None;
        }
        if self.frame_rotate && frame_rotate_hit(screen, frame.rotation, pos) {
            return Some(Drag::RotateFrame { id });
        }
        if self.free_rotate
            && let Some(photo) = frame.photo.as_ref()
            && rotate_handle_hit(screen, photo.rotation, pos)
        {
            return Some(Drag::Rotate { id });
        }
        None
    }

    pub(in crate::ui) fn gesture_at(&self, rect: egui::Rect, pos: egui::Pos2) -> Option<Drag> {
        let layout = self.layout()?;
        if let Some(drag) = self.selected_handle_gesture(layout, rect, pos) {
            return Some(drag);
        }
        let ratio = layout.ratio.value();
        let (nx, ny) = screen_to_norm(rect, layout.canvas_count, pos);
        let id = layout.frame_at(nx, ny)?;
        let frame = layout.frame(id)?;
        if self.edit_frame {
            return Some(Drag::MoveFrame {
                id,
                grab_x: nx - frame.x,
                grab_y: ny - frame.y,
            });
        }
        let fit = cover_fit(frame, ratio)?;
        let (fx, fy) = frame_local(frame, ratio, nx, ny);
        let (local_x, local_y) = photo_local(frame, ratio, fx, fy);
        Some(Drag::Pan {
            id,
            grab_x: local_x - fit.x,
            grab_y: local_y - fit.y,
        })
    }

    pub(in crate::ui) fn strip_cursor(&self, response: &egui::Response, rect: egui::Rect) {
        if self.crop_session.is_some() {
            if let Some(icon) = self.crop_cursor(response, rect) {
                response.clone().on_hover_cursor(icon);
            }
            return;
        }
        let icon = match self.drag {
            Some(
                Drag::MoveFrame { .. }
                | Drag::Pan { .. }
                | Drag::Rotate { .. }
                | Drag::RotateFrame { .. },
            ) => Some(egui::CursorIcon::Grabbing),
            Some(Drag::ResizeFrame { handle, .. }) => Some(cursor_for(handle)),
            None => {
                if response.ctx.dragged_id() == Some(egui::Id::unique("strip-pan")) {
                    Some(egui::CursorIcon::Grabbing)
                } else {
                    self.hover_cursor(response, rect)
                }
            }
        };
        if let Some(icon) = icon {
            response.clone().on_hover_cursor(icon);
        }
    }

    pub(in crate::ui) fn hover_cursor(
        &self,
        response: &egui::Response,
        rect: egui::Rect,
    ) -> Option<egui::CursorIcon> {
        let pos = response
            .hover_pos()
            .or_else(|| response.ctx.input(|input| input.pointer.hover_pos()))?;
        self.cursor_at(rect, pos)
    }

    fn selected_handle_cursor(
        &self,
        layout: &Layout,
        rect: egui::Rect,
        pos: egui::Pos2,
    ) -> Option<egui::CursorIcon> {
        let id = self.selected?;
        let frame = layout.frame(id)?;
        let screen = frame_screen(rect, layout.canvas_count, frame);
        if self.crop_session.is_none() {
            if self.frame_rotate && frame_rotate_hit(screen, frame.rotation, pos) {
                return Some(egui::CursorIcon::Grab);
            }
            if self.free_rotate
                && let Some(photo) = frame.photo.as_ref()
                && rotate_handle_hit(screen, photo.rotation, pos)
            {
                return Some(egui::CursorIcon::Grab);
            }
        }
        if self.edit_frame
            && let Some(handle) = spun_handle_at(screen, frame.rotation, pos)
        {
            return Some(cursor_for(handle));
        }
        None
    }

    pub(in crate::ui) fn cursor_at(
        &self,
        rect: egui::Rect,
        pos: egui::Pos2,
    ) -> Option<egui::CursorIcon> {
        let layout = self.layout()?;
        if let Some(icon) = self.selected_handle_cursor(layout, rect, pos) {
            return Some(icon);
        }
        let (nx, ny) = screen_to_norm(rect, layout.canvas_count, pos);
        let id = layout.frame_at(nx, ny)?;
        if self.edit_frame || layout.frame(id).is_some_and(|frame| frame.photo.is_some()) {
            None
        } else {
            Some(egui::CursorIcon::PointingHand)
        }
    }

    pub(in crate::ui) fn canvas_under_frame(&self, id: FrameId) -> Option<usize> {
        self.layout()?
            .most_overlapping_canvas(id, self.active_canvas)
    }

    pub(super) fn canvas_index_at(&self, strip: egui::Rect, pos: egui::Pos2) -> Option<usize> {
        let count = self.metrics()?.1;
        let (x, y) = screen_to_norm(strip, count, pos);
        canvas_at(count, x, y)
    }
}

fn frame_rotate_hit(screen: egui::Rect, angle: f32, pos: egui::Pos2) -> bool {
    let (_, handle) = rotate_handle_geometry(screen, 0.0);
    let handle = rotate_around(screen.center(), handle, angle);
    handle.distance(pos) <= 16.0
}
