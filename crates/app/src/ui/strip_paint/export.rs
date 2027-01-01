use eframe::egui;
use pudduscroll_core::{Frame, border_thickness, cover_fit, frame_intersects_canvas};

use crate::ui::draw::{
    StripPass, crop_uv, frame_screen, frame_screen_corners, norm_rect, paint_clipped_image,
    paint_loading, paint_photo_border, paint_rotated_photo, paint_spun_border, paint_spun_photo,
    photo_screen,
};
use crate::ui::{PudduScrollApp, Route};

impl PudduScrollApp {
    pub(in crate::ui) fn paint_export_preview(
        &self,
        ui: &mut egui::Ui,
        fitted: egui::Rect,
        index: usize,
    ) {
        let painter = ui.painter().with_clip_rect(fitted);
        painter.rect_filled(fitted, 0.0, egui::Color32::WHITE);
        let Some(layout) = self.layout() else {
            return;
        };
        let count = layout.canvas_count;
        if count == 0 || index >= count {
            return;
        }
        let ratio = layout.ratio.value();
        let strip = egui::Rect::from_min_size(
            egui::pos2(fitted.min.x - index as f32 * fitted.width(), fitted.min.y),
            egui::vec2(fitted.width() * count as f32, fitted.height()),
        );
        let mut ordered: Vec<&Frame> = layout
            .frames
            .iter()
            .filter(|frame| frame.photo.is_some() && frame_intersects_canvas(frame, index, ratio))
            .collect();
        ordered.sort_by_key(|frame| frame.z);
        let pass = StripPass {
            rect: strip,
            clip: fitted,
            count,
            ratio,
        };
        for frame in ordered {
            self.paint_export_frame(ui, &painter, pass, frame);
        }
    }

    fn paint_export_frame(
        &self,
        ui: &mut egui::Ui,
        painter: &egui::Painter,
        pass: StripPass,
        frame: &Frame,
    ) {
        let StripPass {
            rect: strip,
            clip,
            count,
            ratio,
        } = pass;
        let Some(photo) = &frame.photo else {
            return;
        };
        let screen = frame_screen(strip, count, frame);
        let Some(asset) = self.assets.get(&frame.id) else {
            let loading_here = matches!(
                self.route,
                Route::Carousel(carousel_id) if self.loading.contains_key(&(carousel_id, frame.id))
            );
            if loading_here {
                paint_loading(ui, screen, clip);
            }
            return;
        };
        let Some(fit) = cover_fit(frame, ratio) else {
            return;
        };
        let canvas_w = strip.width() / count.max(1) as f32;
        if frame.rotation.abs() > 1.0e-4 {
            let corners = frame_screen_corners(strip, count, frame, ratio);
            paint_spun_photo(painter, pass, frame, asset.texture.id(), false);
            let color = frame.border_color;
            paint_spun_border(
                painter,
                &corners,
                border_thickness(frame.border, canvas_w, strip.height()),
                egui::Color32::from_rgba_unmultiplied(color[0], color[1], color[2], color[3]),
            );
            return;
        }
        if photo.rotation.abs() > 1.0e-4 {
            paint_rotated_photo(painter, pass, frame, asset.texture.id(), false);
        } else {
            let cover = norm_rect(strip, count, fit.x, fit.y, fit.w, fit.h);
            let uv = crop_uv(photo.crop, photo.flip_x, photo.flip_y);
            paint_clipped_image(
                painter,
                cover,
                clip.intersect(photo_screen(strip, count, frame)),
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
            egui::vec2(canvas_w, strip.height()),
        );
    }
}
