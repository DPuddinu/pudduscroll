use eframe::egui;
use pudduscroll_core::{CROP_PRESETS, FrameId, LayerMove, render_layout};

const EXPORT_PREVIEW_WIDTH: u32 = 1280;
const TOOL_COUNT: usize = 4;
const TOOL_COLS: usize = 3;
const TOOL_CELL_H: f32 = 64.0;
const ICON_CELL_H: f32 = 48.0;

fn tool_rows(count: usize, cols: usize) -> usize {
    count.div_ceil(cols.max(1))
}

fn rail_mins(body: f32) -> [f32; 2] {
    let split = super::RAIL_SPLIT;
    if body >= TOOL_KEEP_H + LAYERS_FLOOR_H + split {
        let layers = LAYERS_MIN_H.min(body - TOOL_KEEP_H - split);
        return [TOOL_KEEP_H, layers];
    }
    let layers = LAYERS_FLOOR_H.min(body * 0.3);
    [(body - layers - split).max(0.0), layers]
}
const TOOL_KEEP_H: f32 = 220.0;
const LAYERS_MIN_H: f32 = 200.0;
const LAYERS_FLOOR_H: f32 = 48.0;

use super::draw::{
    Glyph, apply_rail_drag, counted, crop_uv, icon_button, paint_glyph, rail_pane_heights,
    rail_splitter, rail_weights_from, section_scroll, short_name,
};
use super::{
    ACCENT, COVER_EMPTY, HAIRLINE, IncomingPhoto, MUTED, PANEL, PudduScrollApp, RailTool, Route,
    SELECT_BG, TEXT,
};

#[derive(Clone, Copy)]
pub(super) enum RailFace {
    Wide,
    Icons,
    Panel,
}

#[derive(Clone, Copy)]
pub(super) struct LayerDragState {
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
        egui::Stroke::new(1.0, super::HAIRLINE),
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
    pub(super) fn layer_panel(&mut self, ui: &mut egui::Ui) {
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

    pub(super) fn crop_panel(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.heading("Crop");
        if matches!(self.route, Route::Template(_)) {
            ui.label("Frames stay empty in a template.");
            return;
        }
        let Some(id) = self.selected else {
            ui.label("Select a frame to crop its photo.");
            return;
        };
        let Some(frame) = self.layout().and_then(|layout| layout.frame(id)).cloned() else {
            ui.label("Select a frame to crop its photo.");
            return;
        };
        let Some(photo) = frame.photo.clone() else {
            ui.label("This frame is empty.");
            return;
        };
        ui.label(short_name(&photo.name));
        let shown = self
            .crop_session
            .as_ref()
            .filter(|session| session.id == id)
            .map_or(photo.crop, |session| session.crop);
        let ratio = shown.pixel_aspect(photo.image_width, photo.image_height);
        ui.label(egui::RichText::new(format!("Visible {ratio:.2}")).color(MUTED));
        ui.add_space(4.0);
        section_scroll(ui, "crop-list").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for preset in CROP_PRESETS {
                    let armed = self
                        .crop_session
                        .as_ref()
                        .filter(|session| session.id == id)
                        .map(|session| session.preset);
                    let selected = armed.unwrap_or(photo.preset) == preset;
                    let preset_response = ui.selectable_label(selected, preset.label());
                    if preset_response.clicked() {
                        self.open_crop_session(id, preset);
                        ui.ctx().request_repaint();
                    }
                }
            });
        });
        ui.add_space(8.0);
    }

    pub(super) fn snapshot_panel(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.add_space(8.0);
        ui.heading("Snapshots");
        let Route::Carousel(carousel_id) = self.route else {
            ui.label("Open a carousel to use snapshots.");
            return;
        };
        let create = ui.button("New snapshot");
        self.remember("new-snapshot", create.rect);
        if create.clicked() {
            self.open_snapshot_modal();
        }
        ui.add_space(6.0);
        let rows: Vec<(u64, String)> = self
            .library
            .carousels
            .iter()
            .find(|carousel| carousel.id == carousel_id)
            .map(|carousel| {
                carousel
                    .snapshots
                    .iter()
                    .map(|snapshot| (snapshot.id, snapshot.name.clone()))
                    .collect()
            })
            .unwrap_or_default();
        ui.label(egui::RichText::new(counted(rows.len(), "snapshot", "snapshots")).color(MUTED));
        if rows.is_empty() {
            ui.label("No snapshots yet.");
            return;
        }
        section_scroll(ui, "snapshot-list").show(ui, |ui| {
            for (id, name) in rows {
                let (row, response) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 40.0),
                    egui::Sense::click(),
                );
                if response.clicked() {
                    self.apply_named_snapshot(id, ctx);
                }
                response
                    .clone()
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                ui.painter().text(
                    row.min + egui::vec2(8.0, 11.0),
                    egui::Align2::LEFT_TOP,
                    short_name(&name),
                    egui::FontId::proportional(14.0),
                    TEXT,
                );
                let pointer_on_row = ui.input(|input| {
                    input
                        .pointer
                        .latest_pos()
                        .is_some_and(|pos| row.contains(pos))
                });
                if ui.rect_contains_pointer(row) || pointer_on_row {
                    let button = 22.0;
                    let rect = egui::Rect::from_min_size(
                        egui::pos2(row.right() - 4.0 - button, row.center().y - button * 0.5),
                        egui::vec2(button, button),
                    );
                    if icon_button(ui, rect, ("snap-del", id), true, false, Glyph::Bin).clicked() {
                        self.confirm = Some(super::Confirm::DeleteSnapshot(id));
                    }
                }
            }
        });
        ui.add_space(8.0);
    }

    pub(super) fn ensure_preview(&mut self, ctx: &egui::Context) {
        if !self.export_open {
            return;
        }
        let Some(layout) = self.layout().cloned() else {
            return;
        };
        if layout.canvas_count == 0 {
            return;
        }
        if self.preview_index >= layout.canvas_count {
            self.preview_index = layout.canvas_count - 1;
        }
        let key = (self.geometry_revision, self.preview_index);
        if self.preview_key == Some(key) || self.preview_job == Some(key) {
            return;
        }
        let index = self.preview_index;
        let sources = self.preview_sources(index);
        self.preview_job = Some(key);
        let tx = self.photo_tx.clone();
        crate::host::spawn(move || {
            let images = super::actions::resolve_preview_images(sources);
            let image = render_layout(&layout, index, &images, EXPORT_PREVIEW_WIDTH);
            let _ = tx.send(IncomingPhoto::PhonePreview {
                revision: key.0,
                index,
                image,
            });
        });
        ctx.request_repaint();
    }
}

impl PudduScrollApp {
    pub(super) fn paint_rail(&mut self, ui: &mut egui::Ui, rail_rect: egui::Rect, face: RailFace) {
        if !rail_rect.is_positive() {
            return;
        }
        let icons = matches!(face, RailFace::Icons);
        let layer = rail_layer(ui, rail_rect, face);
        let mut rail_ui = ui.new_child(
            egui::UiBuilder::new()
                .id_salt(if icons { "rail-icons" } else { "rail-ui" })
                .max_rect(rail_rect)
                .layer_id(layer)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        rail_ui.set_clip_rect(rail_rect);
        rail_ui.painter().rect_filled(rail_rect, 0.0, PANEL);
        let pad = if icons { 4.0 } else { 12.0 };
        let inner = egui::Rect::from_min_max(
            egui::pos2(rail_rect.left() + pad, rail_rect.top() + 8.0),
            egui::pos2(rail_rect.right() - pad, rail_rect.bottom() - 8.0),
        );
        let ctx = rail_ui.ctx().clone();
        let mut content = rail_ui.new_child(
            egui::UiBuilder::new()
                .id_salt(if icons {
                    "rail-icon-content"
                } else {
                    "rail-content"
                })
                .max_rect(inner)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        content.set_clip_rect(inner);
        let spent = self.paint_rail_header(&mut content, inner, face);
        if !icons {
            self.paint_rail_panes(&mut content, inner, spent, &ctx);
        }
    }

    fn paint_rail_header(
        &mut self,
        content: &mut egui::Ui,
        inner: egui::Rect,
        face: RailFace,
    ) -> f32 {
        if matches!(face, RailFace::Panel) {
            return 0.0;
        }
        let icons = matches!(face, RailFace::Icons);
        let cols = if icons { 1 } else { TOOL_COLS };
        let cell_h = if icons { ICON_CELL_H } else { TOOL_CELL_H };
        let tiles_h = (tool_rows(TOOL_COUNT, cols) as f32 * cell_h).min(inner.height());
        let tiles_rect = egui::Rect::from_min_size(
            content.cursor().left_top(),
            egui::vec2(inner.width(), tiles_h),
        );
        self.paint_tool_tiles(content, tiles_rect, cols, icons);
        content.allocate_rect(tiles_rect, egui::Sense::hover());
        if !icons {
            content.painter().hline(
                tiles_rect.x_range(),
                tiles_rect.bottom(),
                egui::Stroke::new(1.0, HAIRLINE),
            );
        }
        tiles_h
    }

    fn paint_rail_panes(
        &mut self,
        content: &mut egui::Ui,
        inner: egui::Rect,
        spent: f32,
        ctx: &egui::Context,
    ) {
        let body = (inner.height() - spent).max(0.0);
        let mins = rail_mins(body);
        let mut heights = rail_pane_heights(body, self.rail_weights, mins);

        let tool_rect = egui::Rect::from_min_size(
            content.cursor().left_top(),
            egui::vec2(inner.width(), heights[0]),
        );
        self.remember("rail-tool-body", tool_rect);
        let mut tool_ui = content.new_child(
            egui::UiBuilder::new()
                .id_salt("rail-tool-body")
                .max_rect(tool_rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        tool_ui.set_clip_rect(tool_rect);
        egui::ScrollArea::vertical()
            .id_salt("rail-tool-scroll")
            .show(&mut tool_ui, |ui| match self.rail_tool {
                RailTool::Canvas => self.canvas_panel(ui),
                RailTool::Photo => self.photo_panel(ui),
                RailTool::Crop => self.crop_panel(ui),
                RailTool::Snapshots => self.snapshot_panel(ui, ctx),
            });
        content.allocate_rect(tool_rect, egui::Sense::hover());

        let (drag, stopped) = rail_splitter(content);

        let layers_rect = egui::Rect::from_min_size(
            content.cursor().left_top(),
            egui::vec2(inner.width(), heights[1]),
        );
        let mut layers_ui = content.new_child(
            egui::UiBuilder::new()
                .id_salt("rail-layers-body")
                .max_rect(layers_rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        layers_ui.set_clip_rect(layers_rect);
        self.layer_panel(&mut layers_ui);
        content.allocate_rect(layers_rect, egui::Sense::hover());

        if let Some(delta) = drag {
            heights = apply_rail_drag(heights, 0, delta, mins);
            self.rail_weights = rail_weights_from(heights);
        }
        if stopped {
            self.settings.rail = self.rail_weights;
            if self.can_store {
                self.save_settings();
            }
        }
    }

    fn paint_tool_tiles(&mut self, ui: &mut egui::Ui, rect: egui::Rect, cols: usize, icons: bool) {
        let tools = [
            (RailTool::Canvas, "canvas", Glyph::ToolFrame),
            (RailTool::Photo, "photo", Glyph::ToolPhoto),
            (RailTool::Crop, "crop", Glyph::ToolCrop),
            (RailTool::Snapshots, "snapshots", Glyph::ToolSnapshot),
        ];
        let cell_h = if icons { ICON_CELL_H } else { TOOL_CELL_H };
        let rows = tool_rows(tools.len(), cols);
        let grid_h = (rows as f32 * cell_h).min(rect.height());
        let grid_rect = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), grid_h));
        let cols = cols.max(1);
        let cell_w = grid_rect.width() / cols as f32;
        for (index, (tool, label, glyph)) in tools.into_iter().enumerate() {
            let col = index % cols;
            let row = index / cols;
            let cell = egui::Rect::from_min_size(
                egui::pos2(
                    grid_rect.left() + col as f32 * cell_w,
                    grid_rect.top() + row as f32 * cell_h,
                ),
                egui::vec2(cell_w, cell_h),
            );
            if cell.bottom() <= rect.bottom() + 0.5 {
                self.paint_tool_tile(ui, cell, tool, label, glyph, icons);
            }
        }
    }

    fn paint_tool_tile(
        &mut self,
        ui: &mut egui::Ui,
        cell: egui::Rect,
        tool: RailTool,
        label: &str,
        glyph: Glyph,
        icons: bool,
    ) {
        let selected = self.rail_tool == tool && (!icons || self.rail_open);
        let response = ui.interact(
            cell,
            ui.scope_id().with(("rail-tool", label)),
            egui::Sense::click(),
        );
        if response.clicked() {
            if icons && self.rail_tool == tool {
                self.rail_open = !self.rail_open;
            } else {
                self.rail_tool = tool;
                self.rail_open = true;
            }
        }
        response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(label);
        if selected {
            ui.painter().rect_filled(cell.shrink(2.0), 6.0, SELECT_BG);
        }
        let icon_center = if icons {
            cell.center()
        } else {
            egui::pos2(cell.center().x, cell.top() + 22.0)
        };
        let icon = egui::Rect::from_center_size(icon_center, egui::vec2(22.0, 22.0));
        paint_glyph(
            ui.painter(),
            icon,
            glyph,
            if selected { ACCENT } else { TEXT },
        );
        if !icons {
            ui.painter().text(
                egui::pos2(cell.center().x, cell.bottom() - 14.0),
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::proportional(13.0),
                if selected { ACCENT } else { MUTED },
            );
        }
        self.remember(format!("rail-tool-{label}"), cell);
    }
}

fn rail_layer(ui: &egui::Ui, rail_rect: egui::Rect, face: RailFace) -> egui::LayerId {
    let layer = egui::LayerId::new(
        egui::Order::Debug,
        ui.scope_id().with(match face {
            RailFace::Icons => "rail-icons",
            RailFace::Panel => "rail-panel",
            RailFace::Wide => "rail",
        }),
    );
    ui.ctx().memory_mut(|mem| {
        mem.areas_mut().set_state(
            layer,
            egui::AreaState {
                pivot_pos: Some(rail_rect.left_top()),
                pivot: egui::Align2::LEFT_TOP,
                size: Some(rail_rect.size()),
                interactable: true,
                last_became_visible_at: None,
            },
        );
    });
    layer
}
