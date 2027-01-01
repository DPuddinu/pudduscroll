use eframe::egui;
use pudduscroll_core::Crop;

use super::flip_crop;
use crate::ui::draw::{
    crop_handle_at, crop_to_screen, crop_uv, cursor_for, frame_screen, full_image_screen,
    handle_points, paint_clipped_image, paint_crop_veil, paint_frame, paint_resize_handle,
};
use crate::ui::{CropGesture, PudduScrollApp};

impl PudduScrollApp {
    pub(in crate::ui) fn paint_session_crop(
        &self,
        painter: &egui::Painter,
        strip: egui::Rect,
        clip: egui::Rect,
    ) {
        let Some(session) = self.crop_session.as_ref() else {
            return;
        };
        let Some(frame) = self.layout().and_then(|layout| layout.frame(session.id)) else {
            return;
        };
        let Some(photo) = frame.photo.as_ref() else {
            return;
        };
        let Some(texture) = self.assets.get(&session.id).map(|asset| asset.texture.id()) else {
            return;
        };
        let count = self.metrics().map_or(1, |(_, count)| count);
        let image = full_image_screen(
            frame_screen(strip, count, frame),
            flip_crop(photo.crop, photo.flip_x, photo.flip_y),
        );
        let visible = image.intersect(clip);
        if !visible.is_positive() {
            return;
        }
        let crop_rect = crop_to_screen(image, session.crop);
        let full_uv = crop_uv(Crop::full(), photo.flip_x, photo.flip_y);
        paint_clipped_image(painter, image, clip, full_uv, texture, egui::Color32::WHITE);
        paint_crop_veil(painter, visible, crop_rect);
        let inside_uv = crop_uv(
            flip_crop(session.crop, photo.flip_x, photo.flip_y),
            photo.flip_x,
            photo.flip_y,
        );
        paint_clipped_image(
            painter,
            crop_rect,
            clip,
            inside_uv,
            texture,
            egui::Color32::WHITE,
        );
        paint_frame(
            painter,
            image,
            clip,
            1.0,
            egui::Color32::from_rgb(70, 70, 70),
        );
        paint_frame(painter, crop_rect, clip, 2.0, egui::Color32::WHITE);
    }

    pub(in crate::ui) fn paint_crop_handles(
        &self,
        painter: &egui::Painter,
        strip: egui::Rect,
        clip: egui::Rect,
    ) {
        let Some(crop_rect) = self.session_crop_screen(strip) else {
            return;
        };
        let painter = painter.with_clip_rect(clip);
        for (_, pos) in handle_points(crop_rect) {
            paint_resize_handle(&painter, pos, 11.0, clip);
        }
    }

    pub(in crate::ui) fn crop_cursor(
        &self,
        response: &egui::Response,
        rect: egui::Rect,
    ) -> Option<egui::CursorIcon> {
        let gesture = self.crop_session.as_ref().and_then(|session| session.drag);
        match gesture {
            Some(CropGesture::Move { .. }) => return Some(egui::CursorIcon::Grabbing),
            Some(CropGesture::Resize { handle, .. }) => return Some(cursor_for(handle)),
            None => {}
        }
        let pos = response
            .hover_pos()
            .or_else(|| response.ctx.input(|input| input.pointer.hover_pos()))?;
        let crop_rect = self.session_crop_screen(rect)?;
        if let Some(handle) = crop_handle_at(crop_rect, pos) {
            return Some(cursor_for(handle));
        }
        if crop_rect.contains(pos) {
            return Some(egui::CursorIcon::Grab);
        }
        None
    }

    pub(in crate::ui) fn session_image_screen(&self, strip: egui::Rect) -> Option<egui::Rect> {
        let id = self.crop_session.as_ref()?.id;
        let count = self.layout()?.canvas_count;
        let frame = self.layout()?.frame(id)?;
        let photo = frame.photo.as_ref()?;
        let image = full_image_screen(
            frame_screen(strip, count, frame),
            flip_crop(photo.crop, photo.flip_x, photo.flip_y),
        );
        image.is_positive().then_some(image)
    }

    pub(in crate::ui) fn session_crop_screen(&self, strip: egui::Rect) -> Option<egui::Rect> {
        let image = self.session_image_screen(strip)?;
        let crop = self.crop_session.as_ref()?.crop;
        Some(crop_to_screen(image, crop))
    }
}
