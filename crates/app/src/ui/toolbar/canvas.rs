use eframe::egui;
use pudduscroll_core::{CANVAS_PRESETS, MAX_CANVASES, Turn};

use super::icon_square;
use crate::ui::draw::{Glyph, section_scroll};
use crate::ui::{Confirm, MAX_GRID_CELLS, MIN_GRID_CELLS, PudduScrollApp};

impl PudduScrollApp {
    pub(in crate::ui) fn canvas_panel(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.heading("Canvas");
        section_scroll(ui, "canvas-scroll").show(ui, |ui| {
            self.canvas_ratio_row(ui);
            self.canvas_slot_actions(ui);
            self.canvas_frame_actions(ui);
            self.canvas_grid_controls(ui);
            self.canvas_frame_aspect_row(ui);
        });
    }

    fn canvas_ratio_row(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            for preset in CANVAS_PRESETS {
                let label = preset.label();
                let selected = self.layout().is_some_and(|layout| layout.ratio == preset);
                let response = ui.selectable_label(selected, &label);
                self.remember(format!("canvas-{label}"), response.rect);
                if response.clicked() && self.layout().is_some_and(|layout| layout.ratio != preset)
                {
                    self.checkpoint();
                    if let Some(layout) = self.layout_mut() {
                        layout.set_ratio(preset);
                    }
                    self.note_geometry();
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(layout) = self.layout() {
                    let count =
                        ui.monospace(format!("{:02}/{MAX_CANVASES:02}", layout.canvas_count));
                    self.remember("canvas-count", count.rect);
                }
            });
        });
    }

    fn canvas_slot_actions(&mut self, ui: &mut egui::Ui) {
        let can_add = self
            .layout()
            .is_some_and(|layout| layout.canvas_count > 0 && layout.canvas_count < MAX_CANVASES);
        let chosen = self.removable_canvases();
        ui.horizontal_wrapped(|ui| {
            let add_left = ui.add_enabled(can_add, egui::Button::new("Add canvas left"));
            self.remember("add-canvas-left", add_left.rect);
            if add_left.clicked() && can_add {
                self.add_canvas_beside(false);
            }
            let add = ui.add_enabled(can_add, egui::Button::new("Add canvas right"));
            self.remember("add-canvas", add.rect);
            if add.clicked() && can_add {
                self.add_canvas_command();
            }
            let remove = ui.add_enabled(chosen.is_some(), egui::Button::new("Remove canvas"));
            self.remember("remove-canvas", remove.rect);
            if remove.clicked()
                && let Some(chosen) = chosen
            {
                self.confirm = Some(Confirm::RemoveCanvases(chosen));
            }
        });
    }

    fn canvas_frame_actions(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            self.frame_basic_buttons(ui);
            self.frame_move_button(ui, false, "Move left", "move-frame-left");
            self.frame_move_button(ui, true, "Move right", "move-frame-right");
            self.frame_rotate_buttons(ui);
        });
    }

    fn frame_basic_buttons(&mut self, ui: &mut egui::Ui) {
        let add_frame = ui.button("Add frame");
        self.remember("add-frame", add_frame.rect);
        if add_frame.clicked() {
            self.add_frame_command();
        }
        let edit = ui.add_enabled(
            self.selected.is_some(),
            egui::Button::new("Edit frame").selected(self.edit_frame),
        );
        self.remember("edit-frame", edit.rect);
        if edit.clicked() {
            self.edit_frame = !self.edit_frame;
        }
        let can_load = self.selected_has_photo();
        let load = ui.add_enabled(can_load, egui::Button::new("Load image"));
        self.remember("load-image", load.rect);
        if load.clicked()
            && let Some(id) = self.selected
        {
            self.confirm = Some(Confirm::LoadImage(id));
        }
        let remove_frame =
            ui.add_enabled(self.selected.is_some(), egui::Button::new("Remove frame"));
        self.remember("remove-frame", remove_frame.rect);
        if remove_frame.clicked()
            && let Some(id) = self.selected
        {
            self.confirm = Some(Confirm::RemoveFrame(id));
        }
    }

    fn frame_move_button(&mut self, ui: &mut egui::Ui, right: bool, label: &str, key: &str) {
        let enabled = self.selected.is_some_and(|id| {
            self.layout()
                .is_some_and(|layout| layout.can_move_frame(id, right))
        });
        let button = ui.add_enabled(enabled, egui::Button::new(label));
        self.remember(key, button.rect);
        if button.clicked()
            && enabled
            && let Some(id) = self.selected
        {
            self.checkpoint();
            if self
                .layout_mut()
                .is_some_and(|layout| layout.move_frame(id, right))
            {
                self.note_geometry();
            }
        }
    }

    fn frame_rotate_buttons(&mut self, ui: &mut egui::Ui) {
        let ready = self.selected.is_some();
        for (key, tip, glyph, turn) in [
            (
                "rotate-frame-ccw",
                "CCW 90",
                Glyph::RotateCcw,
                Turn::Counterclockwise,
            ),
            ("rotate-frame-cw", "CW 90", Glyph::RotateCw, Turn::Clockwise),
        ] {
            let button = icon_square(ui, key, ready, false, glyph).on_hover_text(tip);
            self.remember(key, button.rect);
            if button.clicked()
                && let Some(id) = self.selected
            {
                self.checkpoint();
                if let Some(layout) = self.layout_mut() {
                    layout.turn_frame(id, turn);
                }
                self.note_geometry();
            }
        }
        let free = icon_square(
            ui,
            "rotate-frame-free",
            ready,
            self.frame_rotate && ready,
            Glyph::RotateFree,
        )
        .on_hover_text("Free");
        self.remember("rotate-frame-free", free.rect);
        if free.clicked() {
            self.frame_rotate = !self.frame_rotate;
            if self.frame_rotate {
                self.free_rotate = false;
                self.status = "Drag the handle to rotate".to_string();
            }
        }
    }

    fn canvas_grid_controls(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let grid = ui.checkbox(&mut self.show_grid, "Grid");
            self.remember("grid", grid.rect);
            let snap = ui.checkbox(&mut self.snap_to_grid, "Snap");
            self.remember("snap", snap.rect);
        });
        ui.label("Squares");
        let previous = self.grid_cells();
        let mut cells = previous;
        let slider = ui.add(
            egui::Slider::new(&mut cells, MIN_GRID_CELLS..=MAX_GRID_CELLS).trailing_fill(true),
        );
        self.remember("grid-squares", slider.rect);
        if slider.changed() {
            self.edit_grid(previous, cells);
        }
        if slider.drag_stopped() || (slider.changed() && !slider.dragged()) {
            self.persist();
        }
    }

    fn canvas_frame_aspect_row(&mut self, ui: &mut egui::Ui) {
        if !self.edit_frame || self.selected.is_none() {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            for preset in CANVAS_PRESETS {
                let label = preset.label();
                let response = ui.button(&label);
                self.remember(format!("frame-aspect-{label}"), response.rect);
                if response.clicked()
                    && let Some(id) = self.selected
                    && self.layout().is_some()
                {
                    self.checkpoint();
                    if let Some(layout) = self.layout_mut() {
                        layout.set_frame_aspect(id, preset.value());
                    }
                    self.note_geometry();
                }
            }
        });
    }
}
