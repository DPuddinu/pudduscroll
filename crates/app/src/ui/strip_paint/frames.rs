use eframe::egui;
use pudduscroll_core::{Frame, border_thickness, cover_fit};

use crate::ui::draw::{
    StripPass, crop_uv, frame_screen, frame_screen_corners, norm_rect, paint_clipped_image,
    paint_frame_outline, paint_loading, paint_photo_border, paint_plus, paint_rotated_photo,
    paint_spun_border, paint_spun_fill, paint_spun_outline, paint_spun_photo, photo_screen,
};
use crate::ui::{ACCENT, OUTSIDE_FRAME_ALPHA, PudduScrollApp, Route};

impl PudduScrollApp {
    pub(super) fn paint_frame_content(
        &self,
        painter: &egui::Painter,
        pass: StripPass,
        frame: &Frame,
    ) {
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
            paint_spun_photo(painter, pass, frame, asset.texture.id(), true);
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
            paint_rotated_photo(painter, pass, frame, asset.texture.id(), true);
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

    pub(super) fn paint_frame_chrome(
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
