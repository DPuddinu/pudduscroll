use eframe::egui;
use pudduscroll_core::CROP_PRESETS;

use crate::ui::draw::{Glyph, counted, icon_button, section_scroll, short_name};
use crate::ui::{Confirm, MUTED, PudduScrollApp, Route, TEXT};

impl PudduScrollApp {
    pub(in crate::ui) fn crop_panel(&mut self, ui: &mut egui::Ui) {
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

    pub(in crate::ui) fn snapshot_panel(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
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
                        self.confirm = Some(Confirm::DeleteSnapshot(id));
                    }
                }
            }
        });
        ui.add_space(8.0);
    }
}
