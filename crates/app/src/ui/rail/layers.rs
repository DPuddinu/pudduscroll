use eframe::egui;
use pudduscroll_core::{FrameId, LayerMove};

use crate::ui::draw::{counted, crop_uv, section_scroll, short_name};
use crate::ui::{ACCENT, COVER_EMPTY, HAIRLINE, MUTED, PudduScrollApp, SELECT_BG, TEXT};

#[derive(Clone, Copy)]
pub(in crate::ui) struct LayerDragState {
    id: FrameId,
    from_index: usize,
    target_index: usize,
    grab_offset_y: f32,
    pointer_y: f32,
}

const LAYER_ROW_H: f32 = 48.0;
const LAYER_ANIM_SECS: f32 = 0.15;

fn layer_visual_slot(active_drag: Option<LayerDragState>, index: usize, id: FrameId) -> usize {
    let Some(drag) = active_drag else {
        return index;
    };
    if drag.id == id {
        drag.target_index
    } else if drag.from_index < drag.target_index
        && index > drag.from_index
        && index <= drag.target_index
    {
        index - 1
    } else if drag.from_index > drag.target_index
        && index >= drag.target_index
        && index < drag.from_index
    {
        index + 1
    } else {
        index
    }
}

fn paint_layer_placeholder(painter: &egui::Painter, list_rect: egui::Rect, slot: usize) {
    let slot_rect = egui::Rect::from_min_size(
        egui::pos2(
            list_rect.left(),
            list_rect.top() + slot as f32 * LAYER_ROW_H,
        ),
        egui::vec2(list_rect.width(), LAYER_ROW_H),
    );
    painter.rect_stroke(
        slot_rect.shrink(1.0),
        6.0,
        egui::Stroke::new(1.0, HAIRLINE),
        egui::StrokeKind::Inside,
    );
}

fn paint_layer_drop_line(painter: &egui::Painter, list_rect: egui::Rect, drag: LayerDragState) {
    let line_slot = if drag.target_index > drag.from_index {
        drag.target_index + 1
    } else {
        drag.target_index
    };
    let line_y = list_rect.top() + line_slot as f32 * LAYER_ROW_H;
    painter.line_segment(
        [
            egui::pos2(list_rect.left() + 4.0, line_y),
            egui::pos2(list_rect.right() - 4.0, line_y),
        ],
        egui::Stroke::new(2.0, ACCENT),
    );
}

impl PudduScrollApp {
    pub(in crate::ui) fn layer_panel(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.heading("Layers");
        let rows = self.layer_rows();
        ui.label(egui::RichText::new(counted(rows.len(), "frame", "frames")).color(MUTED));
        ui.add_space(4.0);
        if rows.is_empty() {
            self.layer_drag = None;
            ui.label("No frames yet.");
        }
        section_scroll(ui, "layers-list").show(ui, |ui| {
            let count = rows.len();
            if count == 0 {
                return;
            }
            let total_h = count as f32 * LAYER_ROW_H;
            let (list_rect, _) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), total_h),
                egui::Sense::hover(),
            );
            self.update_layer_drag(ui, &rows, list_rect, count);
            let active_drag = self.layer_drag;
            let mut lifted_row: Option<(usize, FrameId, String, Option<egui::Rect>, egui::Rect)> =
                None;

            for (index, (id, name, uv)) in rows.iter().enumerate() {
                let is_lifted = active_drag.is_some_and(|drag| drag.id == *id);
                let slot = layer_visual_slot(active_drag, index, *id);
                let target_y = list_rect.top() + slot as f32 * LAYER_ROW_H;
                let anim_y = ui.ctx().animate_value_with_time(
                    egui::Id::unique(("layer-slot-y", id.0)),
                    target_y,
                    LAYER_ANIM_SECS,
                );
                let row_y = match active_drag {
                    Some(drag) if is_lifted => (drag.pointer_y - drag.grab_offset_y)
                        .clamp(list_rect.top(), list_rect.bottom() - LAYER_ROW_H),
                    _ => anim_y,
                };
                let row = egui::Rect::from_min_size(
                    egui::pos2(list_rect.left(), row_y),
                    egui::vec2(list_rect.width(), LAYER_ROW_H),
                );
                if is_lifted {
                    lifted_row = Some((index, *id, name.clone(), *uv, row));
                    paint_layer_placeholder(ui.painter(), list_rect, slot);
                } else {
                    self.paint_layer_row(ui, index, count, *id, name, *uv, row, false);
                }
            }

            if let Some(drag) = active_drag {
                paint_layer_drop_line(ui.painter(), list_rect, drag);
            }
            if let Some((index, id, name, uv, row)) = lifted_row {
                self.paint_layer_row(ui, index, count, id, &name, uv, row, true);
            }
            self.finish_layer_drag(ui);
        });
        ui.add_space(8.0);
    }

    fn update_layer_drag(
        &mut self,
        ui: &egui::Ui,
        rows: &[(FrameId, String, Option<egui::Rect>)],
        list_rect: egui::Rect,
        count: usize,
    ) {
        let Some(drag) = self.layer_drag.as_mut() else {
            return;
        };
        if !rows.iter().any(|(id, _, _)| *id == drag.id) {
            self.layer_drag = None;
            return;
        }
        if let Some(pos) = ui.input(|input| input.pointer.latest_pos()) {
            drag.pointer_y = pos.y;
        }
        let rel = (drag.pointer_y - list_rect.top()) / LAYER_ROW_H;
        drag.target_index = rel.floor().clamp(0.0, (count - 1) as f32) as usize;
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    }

    fn finish_layer_drag(&mut self, ui: &egui::Ui) {
        if ui.input(|input| input.pointer.any_released())
            && let Some(drag) = self.layer_drag.take()
            && drag.target_index != drag.from_index
            && self
                .layout_mut()
                .is_some_and(|layout| layout.move_layer_to_front_index(drag.id, drag.target_index))
        {
            self.note_geometry();
        }
    }

    fn layer_rows(&self) -> Vec<(FrameId, String, Option<egui::Rect>)> {
        self.layout()
            .map(|layout| {
                layout
                    .frames_front_to_back()
                    .into_iter()
                    .map(|frame| {
                        let name = frame
                            .photo
                            .as_ref()
                            .map_or_else(|| "Frame".to_string(), |photo| photo.name.clone());
                        let uv = frame
                            .photo
                            .as_ref()
                            .map(|photo| crop_uv(photo.crop, photo.flip_x, photo.flip_y));
                        (frame.id, name, uv)
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "layer row draws positioned slot with optional lifted drag state"
    )]
    fn paint_layer_row(
        &mut self,
        ui: &mut egui::Ui,
        index: usize,
        count: usize,
        id: FrameId,
        name: &str,
        uv: Option<egui::Rect>,
        row: egui::Rect,
        lifted: bool,
    ) {
        let selected = self.selected == Some(id);
        let grip_size = 24.0;
        let grip_rect = egui::Rect::from_min_size(
            egui::pos2(
                row.right() - grip_size - 4.0,
                row.center().y - grip_size * 0.5,
            ),
            egui::vec2(grip_size, grip_size),
        );
        let body_rect =
            egui::Rect::from_min_max(row.left_top(), egui::pos2(grip_rect.left(), row.bottom()));

        let response = ui.interact(
            body_rect,
            egui::Id::unique(("layer-row", id.0)),
            egui::Sense::click(),
        );
        if response.clicked() {
            self.selected = Some(id);
            self.active_canvas = self.canvas_under_frame(id);
        }
        response.context_menu(|ui| self.layer_row_menu(ui, index, count, id));
        let grip_hovered = self.handle_layer_grip(ui, grip_rect, id, index, row, lifted);

        let painter = ui.painter();
        if lifted || selected {
            painter.rect_filled(row, 6.0, SELECT_BG);
        }
        if lifted {
            painter.rect_stroke(
                row.shrink(0.5),
                6.0,
                egui::Stroke::new(1.0, ACCENT),
                egui::StrokeKind::Inside,
            );
        }
        let thumb =
            egui::Rect::from_min_size(row.min + egui::vec2(6.0, 4.0), egui::vec2(40.0, 40.0));
        painter.rect_filled(thumb, 2.0, COVER_EMPTY);
        if let Some(uv) = uv
            && let Some(asset) = self.assets.get(&id)
        {
            painter.image(asset.texture.id(), thumb, uv, egui::Color32::WHITE);
        }
        painter.text(
            row.min + egui::vec2(54.0, 15.0),
            egui::Align2::LEFT_TOP,
            short_name(name),
            egui::FontId::proportional(14.0),
            if selected || lifted { ACCENT } else { TEXT },
        );
        let dot_color = if lifted || grip_hovered {
            ACCENT
        } else {
            MUTED
        };
        let cx = grip_rect.center().x;
        let cy = grip_rect.center().y;
        for dy in [-5.0, 0.0, 5.0] {
            painter.circle_filled(egui::pos2(cx, cy + dy), 1.6, dot_color);
        }
    }

    fn layer_row_menu(&mut self, ui: &mut egui::Ui, index: usize, count: usize, id: FrameId) {
        for (label, movement, enabled) in [
            ("Move Up", LayerMove::Up, index > 0),
            ("Move Down", LayerMove::Down, index + 1 < count),
            ("Move to Top", LayerMove::Top, index > 0),
            ("Move to Bottom", LayerMove::Bottom, index + 1 < count),
        ] {
            if ui.add_enabled(enabled, egui::Button::new(label)).clicked() {
                if self
                    .layout_mut()
                    .is_some_and(|layout| layout.move_layer(id, movement))
                {
                    self.note_geometry();
                }
                ui.close();
            }
        }
    }

    fn handle_layer_grip(
        &mut self,
        ui: &mut egui::Ui,
        grip_rect: egui::Rect,
        id: FrameId,
        index: usize,
        row: egui::Rect,
        lifted: bool,
    ) -> bool {
        let grip = ui.interact(
            grip_rect,
            egui::Id::unique(("layer-grip", id.0)),
            egui::Sense::drag(),
        );
        let grip = if lifted {
            grip.on_hover_cursor(egui::CursorIcon::Grabbing)
        } else {
            grip.on_hover_cursor(egui::CursorIcon::Grab)
        };
        if grip.drag_started() {
            let pointer_y = ui
                .input(|input| {
                    input
                        .pointer
                        .press_origin()
                        .or_else(|| input.pointer.latest_pos())
                })
                .map_or_else(|| row.center().y, |pos| pos.y);
            self.layer_drag = Some(LayerDragState {
                id,
                from_index: index,
                target_index: index,
                grab_offset_y: (pointer_y - row.top()).clamp(0.0, LAYER_ROW_H),
                pointer_y,
            });
            self.selected = Some(id);
        }
        grip.hovered()
    }
}
