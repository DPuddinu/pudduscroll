mod commands;

use eframe::egui;
use pudduscroll_core::{ExportFormat, quality_description};

use crate::settings::{Command, QUALITY_MAX, QUALITY_MIN, redo_alias};
#[cfg(not(target_arch = "wasm32"))]
use crate::ui::INK;
use crate::ui::{ACCENT, BG, MUTED, PudduScrollApp};

impl PudduScrollApp {
    pub(super) fn settings_screen(&mut self, ui: &mut egui::Ui, full: egui::Rect) {
        ui.painter().rect_filled(full, 0.0, BG);
        let inner = full.shrink(16.0);
        let mut page = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("settings")
                .max_rect(inner)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        page.horizontal(|ui| {
            ui.label(egui::RichText::new("Settings").strong().size(22.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let back = ui.button("Back");
                back.clone().on_hover_cursor(egui::CursorIcon::PointingHand);
                self.remember("settings-back", back.rect);
                if back.clicked() {
                    self.settings_open = false;
                    self.rebind = None;
                }
            });
        });
        page.add_space(18.0);
        egui::ScrollArea::vertical()
            .id_salt("settings-scroll")
            .auto_shrink([false, false])
            .show(&mut page, |ui| {
                ui.heading("Export");
                ui.add_space(8.0);
                self.export_default_controls(ui, "settings");
                #[cfg(not(target_arch = "wasm32"))]
                {
                    ui.add_space(8.0);
                    ui.label("Folder");
                    if let Some(folder) = &self.settings.folder {
                        ui.label(
                            egui::RichText::new(folder.display().to_string())
                                .color(MUTED)
                                .size(13.0),
                        );
                    } else {
                        ui.label(egui::RichText::new("No folder yet.").color(MUTED));
                    }
                    ui.horizontal(|ui| {
                        let choose = ui.add(
                            egui::Button::new(egui::RichText::new("Choose folder").color(INK))
                                .fill(ACCENT),
                        );
                        choose
                            .clone()
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        self.remember("settings-choose-folder", choose.rect);
                        if choose.clicked() {
                            self.choose_default_folder();
                        }
                        if self.settings.folder.is_some() {
                            let clear = ui.button("Clear");
                            clear
                                .clone()
                                .on_hover_cursor(egui::CursorIcon::PointingHand);
                            self.remember("settings-clear-folder", clear.rect);
                            if clear.clicked() {
                                self.settings.folder = None;
                                self.save_settings();
                            }
                        }
                    })
                };
                ui.add_space(18.0);
                ui.heading("Keybindings");
                ui.add_space(8.0);
                self.keybinding_rows(ui);
            });
    }

    pub(super) fn export_default_controls(&mut self, ui: &mut egui::Ui, salt: &str) {
        ui.label("Format");
        ui.horizontal(|ui| {
            let jpeg = ui.selectable_label(self.settings.format == ExportFormat::Jpeg, "JPEG");
            jpeg.clone().on_hover_cursor(egui::CursorIcon::PointingHand);
            self.remember(format!("{salt}-jpeg"), jpeg.rect);
            if jpeg.clicked() && self.settings.format != ExportFormat::Jpeg {
                self.settings.format = ExportFormat::Jpeg;
                self.schedule_estimate();
                self.save_settings();
            }
            let png = ui.selectable_label(self.settings.format == ExportFormat::Png, "PNG");
            png.clone().on_hover_cursor(egui::CursorIcon::PointingHand);
            self.remember(format!("{salt}-png"), png.rect);
            if png.clicked() && self.settings.format != ExportFormat::Png {
                self.settings.format = ExportFormat::Png;
                self.schedule_estimate();
                self.save_settings();
            }
        });
        ui.add_space(8.0);
        if self.settings.format == ExportFormat::Jpeg {
            ui.label("Quality");
            let slider = ui.add(
                egui::Slider::new(&mut self.settings.quality, QUALITY_MIN..=QUALITY_MAX)
                    .show_value(false)
                    .trailing_fill(true),
            );
            self.remember(format!("{salt}-quality"), slider.rect);
            if slider.changed() {
                self.schedule_estimate();
            }
            if slider.drag_stopped() || (slider.changed() && !slider.dragged()) {
                self.save_settings();
            }
            ui.label(quality_description(
                self.settings.quality,
                self.settings.format,
            ));
            if self.settings.quality >= QUALITY_MAX {
                ui.label(egui::RichText::new("Highest JPEG quality.").color(MUTED));
            } else {
                ui.label(egui::RichText::new("Stronger compression toward the left.").color(MUTED));
            }
        } else {
            ui.label(quality_description(
                self.settings.quality,
                self.settings.format,
            ));
            ui.label(egui::RichText::new("No extra loss beyond the source. PNG.").color(MUTED));
        }
    }

    pub(super) fn save_settings(&mut self) {
        if let Err(error) = self.settings.save() {
            self.toast(error);
        }
    }

    pub(super) fn open_settings(&mut self) {
        if !self.settings_open {
            self.toggle_settings();
        }
    }

    fn toggle_settings(&mut self) {
        if self.settings_open {
            self.settings_open = false;
            self.rebind = None;
            return;
        }
        self.close_export_modal();
        self.link_open = false;
        self.create_open = false;
        self.about_open = false;
        self.confirm = None;
        self.cancel_overwrite();
        self.rebind = None;
        self.settings_open = true;
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn choose_default_folder(&mut self) {
        let mut dialog = rfd::FileDialog::new().set_title("Export folder");
        if let Some(dir) = &self.settings.folder
            && dir.is_dir()
        {
            dialog = dialog.set_directory(dir);
        }
        let Some(dir) = dialog.pick_folder() else {
            return;
        };
        self.settings.folder = Some(dir);
        self.save_settings();
    }

    fn keybinding_rows(&mut self, ui: &mut egui::Ui) {
        egui::Grid::new("keybindings")
            .num_columns(3)
            .spacing(egui::vec2(16.0, 8.0))
            .show(ui, |ui| {
                for command in Command::ALL {
                    self.keybinding_row(ui, command);
                }
            });
    }

    fn keybinding_row(&mut self, ui: &mut egui::Ui, command: Command) {
        ui.label(command.label());
        let capturing = self.rebind == Some(command);
        let (label, color) = if capturing {
            ("Press a key".to_string(), ACCENT)
        } else {
            (self.binding_label(command, ui.ctx()), MUTED)
        };
        ui.label(egui::RichText::new(label).color(color).size(13.0));
        if command.rebindable() {
            let title = if capturing { "Cancel" } else { "Change" };
            let change = ui.button(title);
            change
                .clone()
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            self.remember(format!("bind-{}", command.id()), change.rect);
            if change.clicked() {
                self.rebind = (!capturing).then_some(command);
            }
        } else {
            ui.label("");
        }
        ui.end_row();
    }

    fn binding_label(&self, command: Command, ctx: &egui::Context) -> String {
        let mut text = shortcut_text(self.settings.binding(command), ctx);
        if command == Command::Redo {
            let alias = redo_alias();
            if self.settings.binding(Command::Redo) != alias && self.settings.owner(alias).is_none()
            {
                text.push_str(", ");
                text.push_str(&shortcut_text(alias, ctx));
            }
        }
        text
    }
}

fn shortcut_text(shortcut: egui::KeyboardShortcut, ctx: &egui::Context) -> String {
    let mut text = egui::ModifierNames::NAMES.format(&shortcut.modifiers, ctx.os().is_mac());
    if !text.is_empty() {
        text.push('+');
    }
    text.push_str(shortcut.logical_key.symbol_or_name());
    text
}
