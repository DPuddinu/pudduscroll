use eframe::egui;

use super::draw::{
    Glyph, apply_rail_drag, paint_glyph, rail_pane_heights, rail_splitter, rail_weights_from,
};
use super::{ACCENT, HAIRLINE, MUTED, PANEL, PudduScrollApp, RailTool, SELECT_BG, TEXT};

mod layers;
mod panels;

pub(super) use layers::LayerDragState;

const TOOL_COUNT: usize = 4;
const TOOL_COLS: usize = 3;
const TOOL_CELL_H: f32 = 64.0;
const ICON_CELL_H: f32 = 48.0;
const TOOL_KEEP_H: f32 = 220.0;
const LAYERS_MIN_H: f32 = 200.0;
const LAYERS_FLOOR_H: f32 = 48.0;

#[derive(Clone, Copy)]
pub(super) enum RailFace {
    Wide,
    Icons,
    Panel,
}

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
