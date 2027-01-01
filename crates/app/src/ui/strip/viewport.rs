use eframe::egui;
use pudduscroll_core::frame_local;

use crate::ui::draw::{
    editor_strip_size, fit_editor_zoom, next_editor_zoom, screen_to_norm, zoom_strip_pan,
};
use crate::ui::{EDITOR_ZOOM_SPEED, PudduScrollApp};

impl PudduScrollApp {
    pub(in crate::ui) fn sync_zoom_basis(&mut self) {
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

    pub(in crate::ui) fn apply_wheel_zoom(
        &mut self,
        ui: &egui::Ui,
        bounds: egui::Rect,
        size: egui::Vec2,
    ) {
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
        if (zoom - self.editor_zoom).abs() <= self.editor_zoom * 1.0e-5 {
            return;
        }
        let new_size = editor_strip_size(bounds, zoom, ratio, count);
        self.strip_pan = zoom_strip_pan(self.strip_pan, size, new_size, pointer - bounds.min);
        self.editor_zoom = zoom;
        self.center_strip = false;
    }

    pub(in crate::ui) fn zoom_edited_frame(&mut self, pointer: egui::Pos2, scroll_y: f32) -> bool {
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

    pub(in crate::ui) fn apply_middle_pan(&mut self, ui: &egui::Ui, bounds: egui::Rect) -> bool {
        if self.export_open
            || self.overwrite_dir.is_some()
            || self.create_open
            || self.confirm.is_some()
            || self.library_resizing
        {
            return false;
        }
        let (down, released, delta, press) = ui.input(|input| {
            let pointer = &input.pointer;
            (
                pointer.button_down(egui::PointerButton::Middle),
                pointer.button_released(egui::PointerButton::Middle),
                pointer.delta(),
                pointer.press_origin(),
            )
        });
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
        if blocked || origin.is_none() {
            return false;
        }
        if !down {
            if released {
                ui.ctx().stop_dragging();
            }
            return false;
        }
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        ui.ctx().set_dragged_id(egui::Id::unique("strip-pan"));
        if delta != egui::Vec2::ZERO {
            self.strip_pan += delta;
            self.center_strip = false;
            self.gesture = "view".to_string();
        }
        true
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

    pub(in crate::ui) fn editor(&mut self, ui: &mut egui::Ui, bounds: egui::Rect) {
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
        let _middle_pan = self.apply_middle_pan(ui, bounds);
        let _ = ui.allocate_rect(bounds, egui::Sense::hover());
        let strip_rect = egui::Rect::from_min_size(bounds.min + self.strip_pan, size);
        ui.scope_builder(egui::UiBuilder::new().max_rect(strip_rect), |ui| {
            ui.set_clip_rect(bounds.intersect(ui.clip_rect()));
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            self.paint_strip(ui, size, bounds);
        });
    }

    pub(in crate::ui) fn paint_strip(
        &mut self,
        ui: &mut egui::Ui,
        size: egui::Vec2,
        bounds: egui::Rect,
    ) {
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

    pub(in crate::ui) fn handle_strip(
        &mut self,
        ctx: &egui::Context,
        rect: egui::Rect,
        editor: egui::Rect,
        layer: egui::LayerId,
    ) {
        if self.crop_session.is_some() {
            self.bg_pan = None;
            self.drag_crop(ctx, rect, editor);
            return;
        }
        self.drag_frame(ctx, rect, editor, layer);
    }
}
