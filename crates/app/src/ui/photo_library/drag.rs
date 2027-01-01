use eframe::egui;

use crate::ui::draw::{frame_screen, screen_to_norm};
use crate::ui::strip_paint::canvas_screen;
use crate::ui::{ACCENT, BG, DecodeTarget, IncomingPhoto, PudduScrollApp, Route};

impl PudduScrollApp {
    pub(in crate::ui) fn paint_library_drag_overlay(
        &mut self,
        ctx: &egui::Context,
        editor_rect: egui::Rect,
    ) {
        let Some((photo_id, mut pos)) = self.library_drag_photo else {
            return;
        };
        let Route::Carousel(carousel_id) = self.route else {
            self.library_drag_photo = None;
            return;
        };
        if let Some(latest) = ctx.input(|input| input.pointer.latest_pos()) {
            pos = latest;
            self.library_drag_photo = Some((photo_id, pos));
        }
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            egui::Id::unique("library-drag-overlay"),
        ));
        self.paint_drag_target(&painter, editor_rect, pos);
        if let Some(tex) = self.library_textures.get(&(carousel_id, photo_id)) {
            paint_drag_preview(&painter, pos, tex.id());
        }
        if ctx.input(|input| input.pointer.any_released()) {
            self.library_drag_photo = None;
            if editor_rect.contains(pos) {
                self.drop_library_photo(ctx, carousel_id, photo_id, pos);
            }
        }
    }

    fn paint_drag_target(&self, painter: &egui::Painter, editor_rect: egui::Rect, pos: egui::Pos2) {
        if !editor_rect.contains(pos) {
            return;
        }
        let Some(strip) = self.strip_rect else {
            return;
        };
        let Some((_, count)) = self.metrics() else {
            return;
        };
        let (nx, ny) = screen_to_norm(strip, count, pos);
        let target_rect = if let Some(frame_id) =
            self.layout().and_then(|layout| layout.frame_at(nx, ny))
            && let Some(frame) = self.layout().and_then(|layout| layout.frame(frame_id))
        {
            frame_screen(strip, count, frame)
        } else if let Some(canvas_idx) = pudduscroll_core::canvas_at(count, nx, ny) {
            canvas_screen(strip, count, canvas_idx)
        } else {
            let canvas_w = strip.width() / count.max(1) as f32;
            egui::Rect::from_center_size(pos, egui::vec2(canvas_w, strip.height()))
        };
        painter.rect_stroke(
            target_rect,
            0.0,
            egui::Stroke::new(2.0, ACCENT),
            egui::StrokeKind::Inside,
        );
    }

    fn drop_library_photo(
        &mut self,
        ctx: &egui::Context,
        carousel_id: u64,
        photo_id: u64,
        pos: egui::Pos2,
    ) {
        let Some(photo) = self
            .library
            .carousels
            .iter()
            .find(|carousel| carousel.id == carousel_id)
            .and_then(|carousel| {
                carousel
                    .library_photos
                    .iter()
                    .find(|item| item.id == photo_id)
            })
            .cloned()
        else {
            return;
        };
        let Some(strip) = self.strip_rect else {
            return;
        };
        let Some((_, count)) = self.metrics() else {
            return;
        };
        let (nx, ny) = screen_to_norm(strip, count, pos);

        let mut placed_outside = false;
        let target_frame =
            if let Some(frame_id) = self.layout().and_then(|layout| layout.frame_at(nx, ny)) {
                self.checkpoint();
                Some(frame_id)
            } else if let Some(canvas_idx) = pudduscroll_core::canvas_at(count, nx, ny) {
                self.checkpoint();
                let id = self.layout_mut().map(|layout| {
                    let id = layout.add_frame(canvas_idx);
                    layout.set_frame_rect(id, canvas_idx as f32, 0.0, 1.0, 1.0);
                    id
                });
                self.active_canvas = Some(canvas_idx);
                id
            } else {
                placed_outside = true;
                let nearest = if count == 0 {
                    0
                } else {
                    (nx.floor() as isize).clamp(0, count as isize - 1) as usize
                };
                self.checkpoint();
                let id = self.layout_mut().map(|layout| {
                    let id = layout.add_frame(nearest);
                    layout.set_frame_rect(id, nx - 0.5, ny - 0.5, 1.0, 1.0);
                    id
                });
                self.active_canvas = Some(nearest);
                id
            };

        let Some(frame_id) = target_frame else {
            return;
        };
        if self.loading.contains_key(&(carousel_id, frame_id)) {
            return;
        }
        let token = self.next_token();
        self.loading.insert((carousel_id, frame_id), token);
        if placed_outside {
            self.edit_frame = true;
        }
        self.library_panel_focus = false;
        self.status = format!("Loading {}…", photo.name);
        ctx.request_repaint();
        let tx = self.photo_tx.clone();
        crate::host::spawn(move || {
            let result = crate::library::load_library_photo(carousel_id, &photo);
            let _ = tx.send(IncomingPhoto::Decoded {
                token,
                target: DecodeTarget::TrayPhoto {
                    carousel_id,
                    frame_id,
                },
                result,
            });
        });
    }
}

fn paint_drag_preview(painter: &egui::Painter, pos: egui::Pos2, tex_id: egui::TextureId) {
    let preview =
        egui::Rect::from_center_size(pos + egui::vec2(18.0, 18.0), egui::vec2(56.0, 56.0));
    painter.rect_filled(preview, 6.0, BG);
    painter.image(
        tex_id,
        preview.shrink(2.0),
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        egui::Color32::from_white_alpha(220),
    );
    painter.rect_stroke(
        preview,
        6.0,
        egui::Stroke::new(1.5, ACCENT),
        egui::StrokeKind::Inside,
    );
}
