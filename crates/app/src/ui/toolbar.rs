use eframe::egui;
use pudduscroll_core::{CANVAS_PRESETS, Flip, FrameId, MAX_CANVASES, Turn};

use super::draw::{Glyph, icon_button, section_scroll, short_name};
use super::history::HistoryKind;
use super::{MAX_GRID_CELLS, MIN_GRID_CELLS, MUTED, PudduScrollApp, Route};

impl PudduScrollApp {
    pub(super) fn toolbar(&mut self, ui: &mut egui::Ui) {
        let kind = match self.route {
            Route::Template(_) => "Template",
            Route::Carousel(_) => "Carousel",
            Route::Home => "",
        };
        let name = self.item_name();
        ui.horizontal_centered(|ui| {
            let home = ui.button("Home");
            self.remember("home", home.rect);
            if home.clicked() {
                self.go_home();
            }
            if matches!(self.route, Route::Carousel(_)) {
                let lib_label = if self.settings.library_open {
                    "Hide library"
                } else {
                    "Library"
                };
                let lib_btn = ui.selectable_label(self.settings.library_open, lib_label);
                self.remember("toggle-library", lib_btn.rect);
                if lib_btn.clicked() {
                    self.settings.library_open = !self.settings.library_open;
                    let _ = self.settings.save();
                }
            }
            ui.label(egui::RichText::new(kind).color(MUTED));
            ui.label(egui::RichText::new(short_name(&name)).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let export = ui.add_enabled(
                    !self.exporting && self.has_photo(),
                    egui::Button::new("Export"),
                );
                self.remember("export", export.rect);
                if export.clicked() {
                    self.open_export();
                }
                if matches!(self.route, Route::Carousel(_)) {
                    let share = ui.add_enabled(!self.sharing, egui::Button::new("Share"));
                    self.remember("share", share.rect);
                    if share.clicked() {
                        self.share_carousel();
                    }
                }
            });
        });
    }

    pub(super) fn canvas_panel(&mut self, ui: &mut egui::Ui) {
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
                self.confirm = Some(super::Confirm::RemoveCanvases(chosen));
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
            self.confirm = Some(super::Confirm::LoadImage(id));
        }
        let remove_frame =
            ui.add_enabled(self.selected.is_some(), egui::Button::new("Remove frame"));
        self.remember("remove-frame", remove_frame.rect);
        if remove_frame.clicked()
            && let Some(id) = self.selected
        {
            self.confirm = Some(super::Confirm::RemoveFrame(id));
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

    pub(super) fn photo_panel(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.heading("Photo");
        if matches!(self.route, Route::Template(_)) {
            ui.label("Frames stay empty in a template.");
            return;
        }
        section_scroll(ui, "photo-scroll").show(ui, |ui| {
            let photo_ready = self.selected_has_photo();
            self.photo_border_controls(ui, photo_ready);
            ui.horizontal_wrapped(|ui| {
                self.photo_transform_buttons(ui, photo_ready);
                self.photo_carousel_buttons(ui, photo_ready);
            });
        });
    }

    fn selected_has_photo(&self) -> bool {
        self.selected.is_some_and(|id| {
            self.layout()
                .and_then(|layout| layout.frame(id))
                .is_some_and(|frame| frame.photo.is_some())
        })
    }

    fn photo_border_controls(&mut self, ui: &mut egui::Ui, photo_ready: bool) {
        let border_edit = photo_ready
            .then_some(self.selected)
            .flatten()
            .and_then(|id| {
                self.layout().and_then(|layout| {
                    layout
                        .frame(id)
                        .map(|frame| (id, frame.border, frame.border_color))
                })
            });
        let Some((id, mut border, color)) = border_edit else {
            egui::Popup::close_id(ui.ctx(), egui::Id::unique("pudduscroll-border-color"));
            return;
        };
        let mut rgb = [color[0], color[1], color[2]];
        ui.label("Border");
        ui.horizontal(|ui| {
            ui.spacing_mut().slider_width = 96.0;
            let slider = ui.add(egui::Slider::new(&mut border, 0.0..=1.0).show_value(false));
            self.remember("border", slider.rect);
            let mut percent = (border * 100.0).round() as i32;
            let number = ui.add_sized(
                [48.0, ui.spacing().interact_size.y],
                egui::DragValue::new(&mut percent).range(0..=100).speed(1.0),
            );
            self.remember("border-value", number.rect);
            let number_changed = number.changed();
            if number_changed {
                border = (percent as f32 / 100.0).clamp(0.0, 1.0);
            }
            let (swatch_rect, color_changed) = border_color_picker(ui, &mut rgb);
            self.remember("border-color", swatch_rect);
            if slider.changed() || color_changed || number_changed {
                self.edit_coalesced(HistoryKind::Border(id.0));
                if let Some(layout) = self.layout_mut() {
                    layout.set_border(id, border);
                    layout.set_border_color(id, [rgb[0], rgb[1], rgb[2], 255]);
                }
                self.note_geometry();
            }
        });
    }

    fn apply_photo_edit(&mut self, id: FrameId, edit: impl FnOnce(&mut pudduscroll_core::Layout)) {
        if self
            .layout()
            .is_none_or(|layout| layout.frame(id).is_none_or(|frame| frame.photo.is_none()))
        {
            return;
        }
        self.checkpoint();
        if let Some(layout) = self.layout_mut() {
            edit(layout);
        }
        self.note_geometry();
    }

    fn photo_transform_buttons(&mut self, ui: &mut egui::Ui, photo_ready: bool) {
        for (key, tip, glyph, turn) in [
            (
                "rotate-ccw",
                "CCW 90",
                Glyph::RotateCcw,
                Turn::Counterclockwise,
            ),
            ("rotate-cw", "CW 90", Glyph::RotateCw, Turn::Clockwise),
        ] {
            let button = icon_square(ui, key, photo_ready, false, glyph).on_hover_text(tip);
            self.remember(key, button.rect);
            if button.clicked()
                && let Some(id) = self.selected
            {
                self.apply_photo_edit(id, |layout| layout.turn_photo(id, turn));
            }
        }
        let free = icon_square(
            ui,
            "rotate-free",
            photo_ready,
            self.free_rotate && photo_ready,
            Glyph::RotateFree,
        )
        .on_hover_text("Free");
        self.remember("rotate-free", free.rect);
        if free.clicked() {
            self.free_rotate = !self.free_rotate;
            if self.free_rotate {
                self.frame_rotate = false;
                self.status = "Drag the handle to rotate".to_string();
            }
        }
        for (key, tip, glyph, flip) in [
            (
                "flip-horizontal",
                "Flip horizontal",
                Glyph::FlipHorizontal,
                Flip::Horizontal,
            ),
            (
                "flip-vertical",
                "Flip vertical",
                Glyph::FlipVertical,
                Flip::Vertical,
            ),
        ] {
            let button = icon_square(ui, key, photo_ready, false, glyph).on_hover_text(tip);
            self.remember(key, button.rect);
            if button.clicked()
                && let Some(id) = self.selected
            {
                self.apply_photo_edit(id, |layout| layout.flip_photo(id, flip));
            }
        }
    }

    fn photo_carousel_buttons(&mut self, ui: &mut egui::Ui, photo_ready: bool) {
        let remove_photo = icon_square(
            ui,
            "remove-photo",
            photo_ready && matches!(self.route, Route::Carousel(_)),
            false,
            Glyph::Bin,
        )
        .on_hover_text("Remove photo");
        self.remember("remove-photo", remove_photo.rect);
        if remove_photo.clicked()
            && let Some(id) = self.selected
        {
            self.confirm = Some(super::Confirm::RemovePhoto(id));
        }
        let Route::Carousel(carousel_id) = self.route else {
            return;
        };
        let busy = self
            .selected
            .is_some_and(|id| self.loading.contains_key(&(carousel_id, id)));
        let from_link = ui.add_enabled(
            self.selected.is_some() && !busy,
            egui::Button::new("Paste from link"),
        );
        self.remember("from-link", from_link.rect);
        if from_link.clicked() {
            self.link_url.clear();
            self.link_open = true;
        }
        if self.paste_ready() {
            let paste = ui.button("Paste image");
            self.remember("paste-image", paste.rect);
            if paste.clicked() {
                self.paste_clipboard(ui.ctx());
            }
        }
    }
}

fn border_color_picker(ui: &mut egui::Ui, rgb: &mut [u8; 3]) -> (egui::Rect, bool) {
    let popup_id = egui::Id::unique("pudduscroll-border-color");
    let open = egui::Popup::is_id_open(ui.ctx(), popup_id);
    let (rect, response) = ui.allocate_exact_size(ui.spacing().interact_size, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let visuals = if open {
            &ui.visuals().widgets.open
        } else {
            ui.style().interact(&response)
        };
        let painted = rect.expand(visuals.expansion);
        ui.painter().rect_filled(
            painted.shrink(1.0),
            visuals.corner_radius,
            egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]),
        );
        ui.painter().rect_stroke(
            painted,
            visuals.corner_radius,
            egui::Stroke::new(1.0, visuals.bg_fill),
            egui::StrokeKind::Inside,
        );
    }
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let swatch_rect = response.rect;
    let mut swatch = response.interact_rect;
    if let Some(to_global) = ui.ctx().layer_transform_to_global(response.layer_id) {
        swatch = to_global * swatch;
    }
    let rail_left = ui.clip_rect().left();
    let anchor = egui::Rect::from_x_y_ranges(rail_left..=rail_left, swatch.y_range());
    let mut picked = egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
    let mut color_changed = false;
    egui::Popup::menu(&response)
        .id(popup_id)
        .anchor(anchor)
        .align(egui::RectAlign::LEFT_START)
        .align_alternatives(&[egui::RectAlign::LEFT, egui::RectAlign::LEFT_END])
        .gap(8.0)
        .width(275.0)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.spacing_mut().slider_width = 275.0;
            color_changed = egui::color_picker::color_picker_color32(
                ui,
                &mut picked,
                egui::color_picker::Alpha::Opaque,
            );
        });
    if color_changed {
        *rgb = [picked.r(), picked.g(), picked.b()];
    }
    (swatch_rect, color_changed)
}

fn icon_square(
    ui: &mut egui::Ui,
    salt: &str,
    enabled: bool,
    selected: bool,
    glyph: Glyph,
) -> egui::Response {
    let side = 30.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::hover());
    icon_button(ui, rect, salt, enabled, selected, glyph)
}
