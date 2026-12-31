use eframe::egui;
use pudduscroll_core::{
    FrameId, FrameRect, Handle, Layout, canvas_at, cover_fit, frame_local,
    frame_rotation_from_pointer, pan_for_origin, photo_local, resize_frame, rotation_from_pointer,
    snap_edited_frame_resize, snap_frame, unrotate_about,
};

use super::draw::{
    cursor_for, editor_strip_size, fit_editor_zoom, frame_screen, grid_step, next_editor_zoom,
    rotate_around, rotate_handle_geometry, rotate_handle_hit, screen_to_norm, spun_handle_at,
    zoom_strip_pan,
};
use super::{Drag, EDITOR_ZOOM_SPEED, PudduScrollApp};

#[derive(Clone, Copy)]
struct StripPointer {
    pressed: bool,
    down: bool,
    released: bool,
    press: Option<egui::Pos2>,
    interact: Option<egui::Pos2>,
    latest: Option<egui::Pos2>,
}

impl StripPointer {
    fn read(ctx: &egui::Context) -> Self {
        ctx.input(|input| {
            let pointer = &input.pointer;
            Self {
                pressed: pointer.primary_pressed(),
                down: pointer.primary_down(),
                released: pointer.primary_released(),
                press: pointer.press_origin(),
                interact: pointer.interact_pos(),
                latest: pointer.latest_pos(),
            }
        })
    }
}

impl PudduScrollApp {
    pub(super) fn sync_zoom_basis(&mut self) {
        let Some(layout) = self.layout() else {
            return;
        };
        let basis = (layout.ratio.width, layout.ratio.height);
        if self.zoom_basis == basis {
            return;
        }
        self.zoom_basis = basis;
        self.strip_pan = egui::Vec2::ZERO;
        self.strip_wheel_pan = false;
        self.center_strip = true;
    }

    pub(super) fn apply_wheel_zoom(&mut self, ui: &egui::Ui, bounds: egui::Rect, size: egui::Vec2) {
        let Some((ratio, count)) = self.metrics() else {
            return;
        };
        let (pointer, scroll, alt_wheel) = ui.input(|input| {
            let alt_wheel = input.modifiers.alt
                || input.events.iter().any(|event| {
                    matches!(
                        event,
                        egui::Event::MouseWheel { modifiers, .. } if modifiers.alt
                    )
                });
            (
                input.pointer.latest_pos(),
                input.smooth_scroll_delta,
                alt_wheel,
            )
        });
        if scroll == egui::Vec2::ZERO {
            self.strip_wheel_pan = false;
            return;
        }
        let Some(pointer) = pointer else {
            return;
        };
        if !bounds.contains(pointer) {
            return;
        }
        if ui
            .layer_id_at(pointer)
            .is_some_and(|layer| layer != ui.layer_id())
        {
            return;
        }
        ui.input_mut(|input| {
            input.smooth_scroll_delta = egui::Vec2::ZERO;
        });
        if alt_wheel {
            self.strip_wheel_pan = true;
        }
        if self.strip_wheel_pan {
            self.strip_pan += egui::vec2(scroll.x + scroll.y, 0.0);
            self.center_strip = false;
            self.gesture = "view".to_string();
            return;
        }
        if self.zoom_edited_frame(pointer, scroll.y) {
            return;
        }
        let zoom = next_editor_zoom(self.editor_zoom, scroll.y);
        if (zoom - self.editor_zoom).abs() < 1.0e-4 {
            return;
        }
        let new_size = editor_strip_size(bounds, zoom, ratio, count);
        self.strip_pan = zoom_strip_pan(self.strip_pan, size, new_size, pointer - bounds.min);
        self.editor_zoom = zoom;
        self.center_strip = false;
    }

    pub(super) fn zoom_edited_frame(&mut self, pointer: egui::Pos2, scroll_y: f32) -> bool {
        if self.crop_session.is_some() || !self.edit_frame || scroll_y.abs() <= f32::EPSILON {
            return false;
        }
        let Some(strip) = self.strip_rect else {
            return false;
        };
        let Some((_, count)) = self.metrics() else {
            return false;
        };
        let Some(id) = self.selected else {
            return false;
        };
        let Some(frame) = self.layout().and_then(|layout| layout.frame(id)) else {
            return false;
        };
        let Some(photo) = frame.photo.as_ref() else {
            return false;
        };
        let ratio = self.metrics().map_or(1.0, |(ratio, _)| ratio);
        let (nx, ny) = screen_to_norm(strip, count, pointer);
        let (local_x, local_y) = frame_local(frame, ratio, nx, ny);
        if local_x < frame.x
            || local_y < frame.y
            || local_x > frame.x + frame.w
            || local_y > frame.y + frame.h
        {
            return false;
        }
        let before = (photo.zoom, photo.pan_x, photo.pan_y);
        let origin = self.zoom_origin();
        let factor = (scroll_y * EDITOR_ZOOM_SPEED).exp();
        if let Some(layout) = self.layout_mut() {
            layout.zoom_photo(id, nx, ny, factor);
        }
        let changed = self
            .layout()
            .and_then(|layout| layout.frame(id))
            .and_then(|frame| frame.photo.as_ref())
            .is_some_and(|photo| {
                (photo.zoom - before.0).abs() > 1.0e-4
                    || (photo.pan_x - before.1).abs() > 1.0e-4
                    || (photo.pan_y - before.2).abs() > 1.0e-4
            });
        if changed {
            self.remember_zoom(origin);
            self.gesture = "zoom".to_string();
            self.note_geometry();
        }
        true
    }

    pub(super) fn space_held(ctx: &egui::Context) -> bool {
        !ctx.egui_wants_keyboard_input() && ctx.input(|input| input.key_down(egui::Key::Space))
    }

    pub(super) fn apply_space_pan(&mut self, ui: &egui::Ui, bounds: egui::Rect) {
        if self.export_open
            || self.overwrite_dir.is_some()
            || self.create_open
            || self.confirm.is_some()
            || !Self::space_held(ui.ctx())
        {
            return;
        }
        let (down, released, delta, press, latest) = ui.input(|input| {
            let pointer = &input.pointer;
            (
                pointer.primary_down(),
                pointer.primary_released(),
                pointer.delta(),
                pointer.press_origin(),
                pointer.latest_pos(),
            )
        });
        let over_editor = latest.is_some_and(|pos| bounds.contains(pos));
        let origin = press.filter(|origin| {
            bounds.contains(*origin)
                && ui
                    .layer_id_at(*origin)
                    .is_none_or(|layer| layer == ui.layer_id())
        });
        let blocked = self.drag.is_some()
            || self
                .crop_session
                .as_ref()
                .is_some_and(|session| session.drag.is_some());
        if over_editor && !blocked {
            ui.ctx().set_cursor_icon(if down && origin.is_some() {
                egui::CursorIcon::Grabbing
            } else {
                egui::CursorIcon::Grab
            });
        }
        if blocked || self.center_strip || origin.is_none() {
            return;
        }
        if !down {
            if released {
                ui.ctx().stop_dragging();
            }
            return;
        }
        ui.ctx().set_dragged_id(egui::Id::unique("strip-pan"));
        if delta == egui::Vec2::ZERO {
            return;
        }
        self.strip_pan += delta;
        self.center_strip = false;
        self.gesture = "view".to_string();
    }

    fn reveal_canvas_pan(&mut self, bounds: egui::Rect, size: egui::Vec2, count: usize) {
        let Some(index) = self.reveal_canvas.take() else {
            return;
        };
        let index = index.min(count.saturating_sub(1));
        let canvas_w = size.x / count.max(1) as f32;
        let left = self.strip_pan.x + index as f32 * canvas_w;
        let right = left + canvas_w;
        let view_w = bounds.width();
        let visible = left >= -0.5 && right <= view_w + 0.5;
        if visible {
            return;
        }
        if canvas_w >= view_w || left < 0.0 {
            self.strip_pan.x = -(index as f32) * canvas_w;
        } else {
            self.strip_pan.x += view_w - right;
        }
    }

    pub(super) fn editor(&mut self, ui: &mut egui::Ui, bounds: egui::Rect) {
        let Some((ratio, count)) = self.metrics() else {
            return;
        };
        let bounds = bounds.intersect(ui.clip_rect());
        ui.shrink_clip_rect(bounds);
        self.view_rect = Some(bounds);
        self.sync_zoom_basis();
        if !self.center_strip {
            let placed = editor_strip_size(bounds, self.editor_zoom, ratio, count);
            let strip = egui::Rect::from_min_size(bounds.min + self.strip_pan, placed);
            if !bounds.intersects(strip) {
                self.center_strip = true;
            }
        }
        if self.center_strip {
            self.editor_zoom = fit_editor_zoom(bounds, ratio, count);
        }
        let size = editor_strip_size(bounds, self.editor_zoom, ratio, count);
        if self.center_strip {
            self.strip_pan = (bounds.size() - size) * 0.5;
            self.center_strip = false;
        }
        self.reveal_canvas_pan(bounds, size, count);
        self.apply_wheel_zoom(ui, bounds, size);
        let size = editor_strip_size(bounds, self.editor_zoom, ratio, count);
        self.apply_space_pan(ui, bounds);
        let _ = ui.allocate_rect(bounds, egui::Sense::hover());
        let strip_rect = egui::Rect::from_min_size(bounds.min + self.strip_pan, size);
        ui.scope_builder(egui::UiBuilder::new().max_rect(strip_rect), |ui| {
            ui.set_clip_rect(bounds.intersect(ui.clip_rect()));
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            self.paint_strip(ui, size, bounds);
        });
    }

    pub(super) fn paint_strip(&mut self, ui: &mut egui::Ui, size: egui::Vec2, bounds: egui::Rect) {
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
        self.strip_rect = Some(rect);
        let layer = ui.layer_id();
        let ctx = ui.ctx().clone();
        self.handle_strip(&ctx, rect, bounds, layer);
        self.plus_rects.clear();
        let clip = bounds.intersect(ui.clip_rect());
        let painter = ui.painter().with_clip_rect(clip);
        self.draw_strip(ui, &painter, rect, clip);
        self.paint_crop_handles(&painter, rect, clip);
        self.paint_frame_handles(&painter, rect, clip);
        self.paint_rotate_handle(&painter, rect, clip);
        self.strip_cursor(&response, rect);
    }

    pub(super) fn handle_strip(
        &mut self,
        ctx: &egui::Context,
        rect: egui::Rect,
        editor: egui::Rect,
        layer: egui::LayerId,
    ) {
        if self.crop_session.is_some() {
            self.drag_crop(ctx, rect, editor);
            return;
        }
        self.drag_frame(ctx, rect, editor, layer);
    }

    pub(super) fn hits_frame_or_handle(&self, rect: egui::Rect, pos: egui::Pos2) -> bool {
        if self.plus_hit(pos) || self.gesture_at(rect, pos).is_some() {
            return true;
        }
        let count = self.metrics().map_or(1, |(_, count)| count);
        let (nx, ny) = screen_to_norm(rect, count, pos);
        self.layout()
            .and_then(|layout| layout.frame_at(nx, ny))
            .is_some()
    }

    pub(super) fn plus_hit(&self, pos: egui::Pos2) -> bool {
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

    pub(super) fn gesture_at(&self, rect: egui::Rect, pos: egui::Pos2) -> Option<Drag> {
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
}

impl PudduScrollApp {
    pub(super) fn drag_frame(
        &mut self,
        ctx: &egui::Context,
        rect: egui::Rect,
        editor: egui::Rect,
        layer: egui::LayerId,
    ) {
        if self.export_open || self.overwrite_dir.is_some() || self.confirm.is_some() {
            return;
        }
        let pointer = StripPointer::read(ctx);
        let touch = ctx.input(egui::InputState::any_touches);
        let space = Self::space_held(ctx);
        if self.drag.is_none() && pointer.pressed && !space {
            self.handle_strip_press(ctx, rect, editor, layer, pointer, touch);
        }
        if self.drag.is_some()
            && (pointer.down || pointer.released)
            && let Some(pos) = pointer.interact.or(pointer.latest).or(pointer.press)
        {
            self.update_drag(rect, pos);
        }
        if self.drag.is_none() && pointer.down && !space {
            self.handle_background_pan(ctx, rect, editor, pointer, touch);
        }
        self.apply_drag_cursor(ctx, rect, editor, pointer, space);
        if pointer.released {
            self.finish_strip_drag(ctx);
        }
    }

    fn handle_strip_press(
        &mut self,
        ctx: &egui::Context,
        rect: egui::Rect,
        editor: egui::Rect,
        layer: egui::LayerId,
        pointer: StripPointer,
        touch: bool,
    ) {
        let Some(origin) = pointer.press.or(pointer.interact).or(pointer.latest) else {
            return;
        };
        if !editor.contains(origin) || ctx.layer_id_at(origin).is_some_and(|hit| hit != layer) {
            return;
        }
        let gesture = self.gesture_at(rect, origin);
        if touch && gesture.as_ref().is_none_or(is_finger_view) {
            self.active_canvas = self
                .canvas_index_at(rect, origin)
                .or_else(|| self.canvas_for_press(rect, origin));
            return;
        }
        let frame_hit = self.hits_frame_or_handle(rect, origin);
        self.active_canvas = if frame_hit {
            self.canvas_for_press(rect, origin)
        } else {
            self.canvas_index_at(rect, origin)
        };
        if (self.active_canvas.is_some() || frame_hit) && !self.plus_hit(origin) {
            self.begin_drag(rect, origin);
        }
    }

    fn handle_background_pan(
        &mut self,
        ctx: &egui::Context,
        rect: egui::Rect,
        editor: egui::Rect,
        pointer: StripPointer,
        touch: bool,
    ) {
        let Some(origin) = pointer.press.filter(|origin| {
            editor.contains(*origin)
                && ctx
                    .layer_id_at(*origin)
                    .is_none_or(|hit| hit.order != egui::Order::Debug)
                && self
                    .gesture_at(rect, *origin)
                    .is_none_or(|drag| touch && is_finger_view(&drag))
        }) else {
            return;
        };
        let Some(pos) = pointer.latest.or(pointer.interact) else {
            return;
        };
        if pos.distance(origin) <= 6.0 {
            return;
        }
        let delta = ctx.input(|input| input.pointer.delta());
        if delta != egui::Vec2::ZERO {
            self.strip_pan += delta;
            self.center_strip = false;
            self.gesture = "view".to_string();
        }
    }

    fn apply_drag_cursor(
        &self,
        ctx: &egui::Context,
        rect: egui::Rect,
        editor: egui::Rect,
        pointer: StripPointer,
        space: bool,
    ) {
        match self.drag {
            Some(
                Drag::MoveFrame { .. }
                | Drag::Pan { .. }
                | Drag::Rotate { .. }
                | Drag::RotateFrame { .. },
            ) => {
                ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                if pointer.down {
                    ctx.set_dragged_id(egui::Id::unique("frame-gesture"));
                }
            }
            Some(Drag::ResizeFrame { handle, .. }) => {
                ctx.set_cursor_icon(cursor_for(handle));
                if pointer.down {
                    ctx.set_dragged_id(egui::Id::unique("frame-gesture"));
                }
            }
            None => {
                let Some(pos) = pointer.latest.or(pointer.interact).or(pointer.press) else {
                    return;
                };
                if !editor.contains(pos) {
                    return;
                }
                if space {
                    let grabbing =
                        pointer.down && pointer.press.is_some_and(|origin| editor.contains(origin));
                    ctx.set_cursor_icon(if grabbing {
                        egui::CursorIcon::Grabbing
                    } else {
                        egui::CursorIcon::Grab
                    });
                } else if let Some(icon) = self.cursor_at(rect, pos) {
                    ctx.set_cursor_icon(icon);
                }
            }
        }
    }

    fn finish_strip_drag(&mut self, ctx: &egui::Context) {
        let Some(drag) = self.drag.take() else {
            return;
        };
        match drag {
            Drag::Pan { .. } => self.gesture = "pan".to_string(),
            Drag::Rotate { .. } | Drag::RotateFrame { .. } => {
                self.gesture = "rotate".to_string();
            }
            Drag::MoveFrame { id, .. } => {
                if self.snap_to_grid {
                    self.snap_released_frame(id);
                    self.gesture = "snap".to_string();
                } else {
                    self.gesture = "frame".to_string();
                }
            }
            Drag::ResizeFrame { id, handle, .. } => {
                if self.snap_to_grid {
                    self.snap_released_resize(id, handle);
                    self.gesture = "snap".to_string();
                } else {
                    self.gesture = "frame".to_string();
                }
            }
        }
        self.seal_drag();
        self.note_geometry();
        ctx.stop_dragging();
    }

    pub(super) fn snap_released_frame(&mut self, id: FrameId) {
        let Some(frame) = self.layout().and_then(|layout| layout.frame(id)).cloned() else {
            return;
        };
        let (x, y) = snap_frame(&frame, grid_step(self.grid_cells()));
        if let Some(layout) = self.layout_mut() {
            layout.set_frame_rect(id, x, y, frame.w, frame.h);
        }
    }

    pub(super) fn snap_released_resize(&mut self, id: FrameId, handle: Handle) {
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

    pub(super) fn begin_drag(&mut self, rect: egui::Rect, pos: egui::Pos2) {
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
            self.selected = None;
            self.edit_frame = false;
            self.drag = None;
        }
    }

    pub(super) fn update_drag(&mut self, rect: egui::Rect, pos: egui::Pos2) {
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
            }
            None => {}
        }
    }

    pub(super) fn strip_cursor(&self, response: &egui::Response, rect: egui::Rect) {
        let cropping = self
            .crop_session
            .as_ref()
            .is_some_and(|session| session.drag.is_some());
        if self.drag.is_none() && !cropping && Self::space_held(&response.ctx) {
            let down = response.ctx.input(|input| input.pointer.primary_down());
            response.clone().on_hover_cursor(if down {
                egui::CursorIcon::Grabbing
            } else {
                egui::CursorIcon::Grab
            });
            return;
        }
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
            None => self.hover_cursor(response, rect),
        };
        if let Some(icon) = icon {
            response.clone().on_hover_cursor(icon);
        }
    }

    pub(super) fn hover_cursor(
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

    pub(super) fn cursor_at(&self, rect: egui::Rect, pos: egui::Pos2) -> Option<egui::CursorIcon> {
        let layout = self.layout()?;
        if let Some(icon) = self.selected_handle_cursor(layout, rect, pos) {
            return Some(icon);
        }
        let (nx, ny) = screen_to_norm(rect, layout.canvas_count, pos);
        let id = layout.frame_at(nx, ny)?;
        if self.edit_frame || layout.frame(id).is_some_and(|frame| frame.photo.is_some()) {
            Some(egui::CursorIcon::Grab)
        } else {
            Some(egui::CursorIcon::PointingHand)
        }
    }

    pub(super) fn canvas_under_frame(&self, id: FrameId) -> Option<usize> {
        let layout = self.layout()?;
        let frame = layout.frame(id)?;
        let count = layout.canvas_count;
        if count == 0 {
            return None;
        }
        let center = frame.x + frame.w * 0.5;
        let index = if center.is_finite() {
            center.floor() as isize
        } else {
            0
        };
        Some(index.clamp(0, count as isize - 1) as usize)
    }

    fn canvas_for_press(&self, strip: egui::Rect, pos: egui::Pos2) -> Option<usize> {
        let count = self.metrics()?.1;
        let (x, y) = screen_to_norm(strip, count, pos);
        if let Some(column) = column_at(count, x) {
            return Some(column);
        }
        let id = self
            .layout()
            .and_then(|layout| layout.frame_at(x, y))
            .or(self.selected)?;
        self.canvas_under_frame(id)
    }

    fn canvas_index_at(&self, strip: egui::Rect, pos: egui::Pos2) -> Option<usize> {
        let count = self.metrics()?.1;
        let (x, y) = screen_to_norm(strip, count, pos);
        canvas_at(count, x, y)
    }
}

fn is_finger_view(drag: &Drag) -> bool {
    matches!(drag, Drag::MoveFrame { .. } | Drag::Pan { .. })
}

fn column_at(count: usize, x: f32) -> Option<usize> {
    if count == 0 || !x.is_finite() || x < 0.0 || x > count as f32 {
        return None;
    }
    if (x - count as f32).abs() <= f32::EPSILON {
        Some(count - 1)
    } else {
        Some(x.floor() as usize)
    }
}

fn frame_rotate_hit(screen: egui::Rect, angle: f32, pos: egui::Pos2) -> bool {
    let (_, handle) = rotate_handle_geometry(screen, 0.0);
    let handle = rotate_around(screen.center(), handle, angle);
    handle.distance(pos) <= 16.0
}
