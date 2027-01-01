use eframe::egui;

use super::draw::{Glyph, icon_button, short_name};
use super::{MUTED, PudduScrollApp, Route};

mod canvas;
mod photo;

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
