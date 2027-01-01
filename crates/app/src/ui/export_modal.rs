use eframe::egui;
use pudduscroll_core::{canvas_file_name, layout_export_width};

use super::draw::{
    Glyph, dialog_frame, dialog_width, fitted_rect, icon_button, section_scroll, short_name,
};
use super::{ACCENT, INK, MUTED, PudduScrollApp, TEXT};

impl PudduScrollApp {
    pub(super) fn link_modal(&mut self, ctx: &egui::Context) {
        if !self.link_open {
            return;
        }
        let modal_id = egui::Id::unique("photo-link");
        let response = egui::Modal::new(modal_id)
            .area(egui::Modal::default_area(modal_id).order(egui::Order::Debug))
            .frame(dialog_frame())
            .show(ctx, |ui| {
                ui.set_min_width(dialog_width(ui.ctx(), 420.0));
                ui.heading("Paste image from link");
                ui.add_space(6.0);
                ui.label("Image link");
                let field = ui.add(
                    egui::TextEdit::singleline(&mut self.link_url)
                        .id_salt("photo-link")
                        .hint_text("https://")
                        .desired_width(360.0),
                );
                self.remember("photo-link", field.rect);
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    let cancel = ui.button("Cancel");
                    self.remember("cancel-link", cancel.rect);
                    if cancel.clicked() {
                        self.link_open = false;
                    }
                    let ready = !self.link_url.trim().is_empty();
                    let add = ui.add_enabled(
                        ready,
                        egui::Button::new(egui::RichText::new("Add").color(INK)).fill(ACCENT),
                    );
                    self.remember("add-link", add.rect);
                    let submit = add.clicked()
                        || (ready
                            && field.lost_focus()
                            && ui.input(|input| input.key_pressed(egui::Key::Enter)));
                    if submit {
                        let url = self.link_url.trim().to_string();
                        if let Some(frame_id) = self.selected {
                            self.spawn_link(ctx, frame_id, url);
                        } else {
                            self.toast("Select a frame");
                        }
                    }
                });
            });
        ctx.move_to_top(egui::LayerId::new(egui::Order::Debug, modal_id));
        if response.should_close() {
            self.link_open = false;
        }
    }

    pub(super) fn export_modal(&mut self, ctx: &egui::Context) {
        if !self.export_open {
            return;
        }
        let view = ctx.content_rect().size();
        let modal_w = dialog_width(ctx, (view.x * 0.70).min(1280.0));
        let image_h = (view.y * 0.55).clamp(80.0, (view.y - 160.0).max(80.0));
        let modal_id = egui::Id::unique("export-options");
        let response = egui::Modal::new(modal_id)
            .area(egui::Modal::default_area(modal_id).order(egui::Order::Debug))
            .frame(dialog_frame())
            .show(ctx, |ui| {
                ui.set_min_width(modal_w);
                ui.heading("Export");
                ui.add_space(4.0);
                let (area, _) =
                    ui.allocate_exact_size(egui::vec2(modal_w, image_h), egui::Sense::hover());
                self.preview_nav(ui);
                self.paint_preview(ui, area);
                ui.add_space(8.0);
                self.export_summary(ui);
                ui.add_space(8.0);
                self.export_default_controls(ui, "export");
                ui.add_space(4.0);
                self.export_estimate_line(ui);
                ui.add_space(12.0);
                self.export_folder_line(ui);
                self.export_action_row(ui);
            });
        ctx.move_to_top(egui::LayerId::new(egui::Order::Debug, modal_id));
        if response.should_close() {
            self.close_export_modal();
        }
    }

    fn export_summary(&self, ui: &mut egui::Ui) {
        let Some(layout) = self.layout() else {
            return;
        };
        let (width, height) = layout.ratio.export_size(layout_export_width(layout));
        let sample = canvas_file_name(&self.item_name(), 0, self.settings.format);
        ui.label(format!(
            "{} canvases · {width}×{height}",
            layout.canvas_count
        ));
        ui.label(egui::RichText::new(format!("Files {sample} and on")).color(MUTED));
    }

    fn export_estimate_line(&self, ui: &mut egui::Ui) {
        let current = (
            self.geometry_revision,
            self.settings.quality,
            self.settings.format,
        );
        if self.estimate_for == Some(current) {
            if let Some(mb) = self.estimate_mb {
                ui.label(
                    egui::RichText::new(format!("About {mb:.2} MB for the carousel")).strong(),
                );
            }
            return;
        }
        let label = if self.estimate_label.is_empty() {
            "Estimating size…".to_string()
        } else {
            self.estimate_label.clone()
        };
        ui.label(egui::RichText::new(label).color(MUTED));
    }

    fn export_folder_line(&self, ui: &mut egui::Ui) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(folder) = &self.settings.folder {
            ui.label(
                egui::RichText::new(folder.display().to_string())
                    .color(MUTED)
                    .size(13.0),
            );
        }
        #[cfg(target_arch = "wasm32")]
        let _ = ui;
    }

    fn export_action_row(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.button("Cancel").clicked() {
                self.close_export_modal();
            }
            #[cfg(target_arch = "wasm32")]
            {
                let confirm = ui.add_enabled(
                    !self.exporting,
                    egui::Button::new(egui::RichText::new("Download").color(INK)).fill(ACCENT),
                );
                self.remember("export-go", confirm.rect);
                if confirm.clicked() {
                    self.start_export();
                    self.close_export_modal();
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let saved = self.settings.folder.is_some();
                if saved {
                    let choose = ui.button("Choose folder");
                    self.remember("export-choose", choose.rect);
                    if choose.clicked() {
                        self.start_export();
                        self.close_export_modal();
                    }
                }
                let label = if saved { "Export" } else { "Choose folder" };
                let confirm = ui.add_enabled(
                    !self.exporting,
                    egui::Button::new(egui::RichText::new(label).color(INK)).fill(ACCENT),
                );
                self.remember("export-go", confirm.rect);
                if confirm.clicked() {
                    if saved {
                        self.export_saved_folder();
                    } else {
                        self.start_export();
                    }
                    self.close_export_modal();
                }
            }
        });
    }

    pub(super) fn overwrite_modal(&mut self, ctx: &egui::Context) {
        if self.overwrite_dir.is_none() {
            return;
        }
        let modal_id = egui::Id::unique("overwrite-export");
        let response = egui::Modal::new(modal_id)
            .area(egui::Modal::default_area(modal_id).order(egui::Order::Debug))
            .frame(dialog_frame())
            .show(ctx, |ui| {
                ui.set_min_width(dialog_width(ui.ctx(), 420.0));
                ui.heading("Overwrite files?");
                ui.add_space(6.0);
                let line = if self.overwrite_names.len() == 1 {
                    "This file is already in the folder."
                } else {
                    "These files are already in the folder."
                };
                ui.label(line);
                ui.add_space(6.0);
                let height = (self.overwrite_names.len() as f32 * 22.0).clamp(22.0, 176.0);
                section_scroll(ui, "overwrite-files")
                    .max_height(height)
                    .show(ui, |ui| {
                        for name in &self.overwrite_names {
                            ui.label(egui::RichText::new(short_name(name)).color(MUTED));
                        }
                    });
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    let cancel = ui.button("Cancel");
                    self.remember("cancel-overwrite", cancel.rect);
                    if cancel.clicked() {
                        self.cancel_overwrite();
                    }
                    let overwrite = ui.add(
                        egui::Button::new(egui::RichText::new("Overwrite").color(INK)).fill(ACCENT),
                    );
                    self.remember("confirm-overwrite", overwrite.rect);
                    if overwrite.clicked() {
                        self.confirm_overwrite();
                    }
                });
            });
        ctx.move_to_top(egui::LayerId::new(egui::Order::Debug, modal_id));
        if response.should_close() {
            self.cancel_overwrite();
        }
    }

    fn preview_nav(&mut self, ui: &mut egui::Ui) {
        let count = self.metrics().map_or(1, |(_, count)| count);
        ui.horizontal(|ui| {
            let button = 34.0;
            let label_w = 64.0;
            let gap = ui.spacing().item_spacing.x;
            let cluster = button + gap + label_w + gap + button;
            let spare = ((ui.available_width() - cluster) * 0.5).max(0.0);
            ui.add_space(spare);
            let (left_rect, _) =
                ui.allocate_exact_size(egui::vec2(button, button), egui::Sense::hover());
            let mut index = self.preview_index;
            if icon_button(ui, left_rect, "preview-prev", index > 0, false, Glyph::Left).clicked()
                && index > 0
            {
                index -= 1;
            }
            let (label_rect, _) =
                ui.allocate_exact_size(egui::vec2(label_w, button), egui::Sense::hover());
            ui.painter().text(
                label_rect.center(),
                egui::Align2::CENTER_CENTER,
                format!("{}/{}", index + 1, count),
                egui::FontId::proportional(16.0),
                TEXT,
            );
            let (right_rect, _) =
                ui.allocate_exact_size(egui::vec2(button, button), egui::Sense::hover());
            if icon_button(
                ui,
                right_rect,
                "preview-next",
                index + 1 < count,
                false,
                Glyph::Right,
            )
            .clicked()
                && index + 1 < count
            {
                index += 1;
            }
            self.preview_index = index;
        });
    }

    fn paint_preview(&mut self, ui: &mut egui::Ui, area: egui::Rect) {
        self.ensure_preview(ui.ctx());
        let ratio = self.metrics().map_or(0.8, |(ratio, _)| ratio);
        let fitted = fitted_rect(area, ratio, 1.0);
        let painter = ui.painter();
        painter.rect_filled(fitted, 0.0, egui::Color32::WHITE);
        if let Some(texture) = &self.preview_texture {
            painter.image(
                texture.id(),
                fitted,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        }
    }
}
