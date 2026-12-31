use eframe::egui;
use pudduscroll_core::CANVAS_PRESETS;

use super::draw::{dialog_frame, dialog_width, short_name};
use super::{ACCENT, Confirm, INK, MUTED, PudduScrollApp, Route, TEXT};

struct ConfirmCopy {
    title: &'static str,
    body: String,
    action: &'static str,
}

fn paint_update_notes(ui: &mut egui::Ui, ctx: &egui::Context, notes: &str) {
    if notes.is_empty() {
        ui.label(egui::RichText::new("A newer build is ready to install.").color(MUTED));
        return;
    }
    egui::ScrollArea::vertical()
        .max_height(280.0)
        .show(ui, |ui| {
            ui.set_min_width(dialog_width(ctx, 400.0));
            for (index, line) in notes.lines().enumerate() {
                if line.is_empty() {
                    continue;
                }
                if index > 0 {
                    ui.add_space(6.0);
                }
                ui.label(egui::RichText::new(line).color(TEXT));
            }
        });
}

impl PudduScrollApp {
    pub(super) fn create_modal(&mut self, ctx: &egui::Context) {
        if !self.create_open {
            return;
        }
        let modal_id = egui::Id::unique("create-template");
        let response = egui::Modal::new(modal_id)
            .area(egui::Modal::default_area(modal_id).order(egui::Order::Debug))
            .frame(dialog_frame())
            .show(ctx, |ui| {
                ui.set_min_width(dialog_width(ctx, 420.0));
                ui.heading("New template");
                ui.add_space(6.0);
                ui.label("Name");
                let name = ui.add(
                    egui::TextEdit::singleline(&mut self.create_name)
                        .id_salt("template-name")
                        .desired_width(dialog_width(ctx, 360.0)),
                );
                self.remember("template-name", name.rect);
                ui.add_space(6.0);
                ui.label("Canvas aspect");
                ui.horizontal(|ui| {
                    for preset in CANVAS_PRESETS {
                        let response =
                            ui.selectable_label(self.create_ratio == preset, preset.label());
                        self.remember(format!("aspect-{}", preset.label()), response.rect);
                        if response.clicked() {
                            self.create_ratio = preset;
                        }
                    }
                });
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    let cancel = ui.button("Cancel");
                    self.remember("cancel-template", cancel.rect);
                    if cancel.clicked() {
                        self.create_open = false;
                    }
                    let ready = !self.create_name.trim().is_empty();
                    let create = ui.add_enabled(
                        ready,
                        egui::Button::new(egui::RichText::new("Create template").color(INK))
                            .fill(ACCENT),
                    );
                    self.remember("create-template", create.rect);
                    if create.clicked() {
                        self.create_template(ctx);
                    }
                });
            });
        ctx.move_to_top(egui::LayerId::new(egui::Order::Debug, modal_id));
        if response.should_close() {
            self.create_open = false;
        }
    }

    pub(super) fn confirm_modal(&mut self, ctx: &egui::Context) {
        if self.confirm.is_none() {
            return;
        }
        let Some(copy) = self.confirm_copy() else {
            self.confirm = None;
            return;
        };
        let modal_id = egui::Id::unique("confirm-delete");
        let mut cancel_clicked = false;
        let mut accept = false;
        let response = egui::Modal::new(modal_id)
            .area(egui::Modal::default_area(modal_id).order(egui::Order::Debug))
            .frame(dialog_frame())
            .show(ctx, |ui| {
                ui.set_min_width(dialog_width(ctx, 420.0));
                ui.heading(copy.title);
                ui.add_space(6.0);
                ui.label(&copy.body);
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    let cancel = ui.button("Cancel");
                    cancel
                        .clone()
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    self.remember("confirm-cancel", cancel.rect);
                    if cancel.clicked() {
                        cancel_clicked = true;
                    }
                    let action = ui.add(
                        egui::Button::new(egui::RichText::new(copy.action).color(INK)).fill(ACCENT),
                    );
                    action
                        .clone()
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    self.remember("confirm-accept", action.rect);
                    if action.clicked() {
                        accept = true;
                    }
                });
            });
        ctx.move_to_top(egui::LayerId::new(egui::Order::Debug, modal_id));
        let close = cancel_clicked || response.should_close();
        let enter = !close
            && !accept
            && response.is_top_modal
            && !response.any_popup_open
            && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
        if close {
            self.confirm = None;
        } else if (accept || enter)
            && let Some(confirm) = self.confirm.take()
        {
            self.apply_confirm(ctx, confirm);
        }
    }

    pub(super) fn about_modal(&mut self, ctx: &egui::Context) {
        if !self.about_open {
            return;
        }
        let modal_id = egui::Id::unique("about");
        let response = egui::Modal::new(modal_id)
            .area(egui::Modal::default_area(modal_id).order(egui::Order::Debug))
            .frame(dialog_frame())
            .show(ctx, |ui| {
                ui.set_min_width(dialog_width(ctx, 360.0));
                ui.heading("PudduScroll");
                ui.add_space(6.0);
                ui.label(format!("Version {}", env!("CARGO_PKG_VERSION")));
                ui.label(env!("CARGO_PKG_AUTHORS"));
                ui.label("2026");
                ui.add_space(6.0);
                ui.hyperlink_to("GitHub", "https://github.com/DPuddinu/pudduscroll");
                ui.add_space(12.0);
                let close = ui.button("Close");
                close
                    .clone()
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                self.remember("about-close", close.rect);
                if close.clicked() {
                    self.about_open = false;
                }
            });
        ctx.move_to_top(egui::LayerId::new(egui::Order::Debug, modal_id));
        if response.should_close() {
            self.about_open = false;
        }
    }

    pub(super) fn update_modal(&mut self, ctx: &egui::Context) {
        let Some(offer) = self.update_offer.clone() else {
            return;
        };
        let modal_id = egui::Id::unique("update-available");
        let mut accept = false;
        let response = egui::Modal::new(modal_id)
            .area(egui::Modal::default_area(modal_id).order(egui::Order::Debug))
            .frame(dialog_frame())
            .show(ctx, |ui| {
                let width = dialog_width(ctx, 420.0);
                ui.set_min_width(width);
                ui.set_max_width(width.max(dialog_width(ctx, 520.0)));
                ui.heading(format!("Version {} is available", offer.version));
                ui.add_space(6.0);
                paint_update_notes(ui, ctx, &offer.notes);
                ui.add_space(12.0);
                accept = self.update_modal_actions(ui);
            });
        ctx.move_to_top(egui::LayerId::new(egui::Order::Debug, modal_id));
        if accept {
            self.begin_update();
        } else if response.should_close() {
            self.update_offer = None;
        }
    }

    fn update_modal_actions(&mut self, ui: &mut egui::Ui) -> bool {
        let mut accept = false;
        ui.horizontal(|ui| {
            let later = ui.button("Later");
            later
                .clone()
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            self.remember("update-later", later.rect);
            if later.clicked() {
                self.update_offer = None;
            }
            let update =
                ui.add(egui::Button::new(egui::RichText::new("Update").color(INK)).fill(ACCENT));
            update
                .clone()
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            self.remember("update-accept", update.rect);
            if update.clicked() {
                accept = true;
            }
        });
        accept
    }

    fn confirm_copy(&self) -> Option<ConfirmCopy> {
        match self.confirm.as_ref()? {
            Confirm::DeleteCarousel(id) => {
                let name = self
                    .library
                    .carousels
                    .iter()
                    .find(|carousel| carousel.id == *id)?
                    .name
                    .clone();
                Some(ConfirmCopy {
                    title: "Delete carousel?",
                    body: format!("{} will be removed.", short_name(&name)),
                    action: "Delete",
                })
            }
            Confirm::DeleteTemplate(id) => {
                let name = self
                    .library
                    .templates
                    .iter()
                    .find(|template| template.id == *id)?
                    .name
                    .clone();
                Some(ConfirmCopy {
                    title: "Delete template?",
                    body: format!("{} will be removed.", short_name(&name)),
                    action: "Delete",
                })
            }
            Confirm::RemoveCanvases(indices) => {
                if indices.is_empty() {
                    return None;
                }
                let (title, body) = if indices.len() == 1 {
                    ("Remove canvas?", "This canvas will be removed.")
                } else {
                    ("Remove canvases?", "These canvases will be removed.")
                };
                Some(ConfirmCopy {
                    title,
                    body: body.to_string(),
                    action: "Remove",
                })
            }
            Confirm::RemoveFrame(_) => Some(ConfirmCopy {
                title: "Remove frame?",
                body: "This frame will be removed.".to_string(),
                action: "Remove",
            }),
            Confirm::RemovePhoto(_) => Some(ConfirmCopy {
                title: "Remove photo?",
                body: "This photo will be removed.".to_string(),
                action: "Remove",
            }),
            Confirm::LoadImage(_) => Some(ConfirmCopy {
                title: "Swap image?",
                body: "This photo will be replaced.".to_string(),
                action: "Load",
            }),
            Confirm::DeleteSnapshot(id) => {
                let Route::Carousel(carousel_id) = self.route else {
                    return None;
                };
                let name = self
                    .library
                    .carousels
                    .iter()
                    .find(|carousel| carousel.id == carousel_id)?
                    .snapshots
                    .iter()
                    .find(|snapshot| snapshot.id == *id)?
                    .name
                    .clone();
                Some(ConfirmCopy {
                    title: "Delete snapshot?",
                    body: format!("{} will be removed.", short_name(&name)),
                    action: "Delete",
                })
            }
            Confirm::DeleteLibraryPhotos(ids) => {
                if ids.is_empty() {
                    return None;
                }
                let body = if ids.len() == 1 {
                    "This photo will be removed from the library.".to_string()
                } else {
                    format!("{} photos will be removed from the library.", ids.len())
                };
                Some(ConfirmCopy {
                    title: "Remove from library?",
                    body,
                    action: "Remove",
                })
            }
        }
    }

    fn apply_confirm(&mut self, ctx: &egui::Context, confirm: Confirm) {
        match confirm {
            Confirm::DeleteTemplate(id) => {
                self.library.delete_template(id);
                self.cover_textures.remove(&id);
                self.cover_pending.remove(&id);
                self.note_geometry();
            }
            Confirm::DeleteCarousel(id) => {
                self.library.delete_carousel(id);
                self.cover_textures.remove(&id);
                self.cover_pending.remove(&id);
                self.note_geometry();
            }
            Confirm::RemoveCanvases(indices) => self.remove_canvases(&indices),
            Confirm::RemoveFrame(id) => self.remove_frame(id),
            Confirm::RemovePhoto(id) => self.remove_photo(id),
            Confirm::LoadImage(id) => self.fill_frame(ctx, id),
            Confirm::DeleteSnapshot(id) => self.delete_named_snapshot(id),
            Confirm::DeleteLibraryPhotos(ids) => {
                if let Route::Carousel(carousel_id) = self.route {
                    let set: std::collections::HashSet<u64> = ids.iter().copied().collect();
                    if self.library.remove_library_photos(carousel_id, &set) {
                        for id in ids {
                            self.library_selected.remove(&id);
                            self.library_textures.remove(&(carousel_id, id));
                        }
                        self.library_anchor = None;
                        self.note_geometry();
                    }
                }
            }
        }
    }

    pub(super) fn snapshot_modal(&mut self, ctx: &egui::Context) {
        if !self.snapshot_open {
            return;
        }
        let modal_id = egui::Id::unique("new-snapshot");
        let response = egui::Modal::new(modal_id)
            .area(egui::Modal::default_area(modal_id).order(egui::Order::Debug))
            .frame(dialog_frame())
            .show(ctx, |ui| {
                ui.set_min_width(dialog_width(ctx, 420.0));
                ui.heading("New Snapshot");
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label("Snapshot Name:");
                    let name = ui.add(
                        egui::TextEdit::singleline(&mut self.snapshot_name)
                            .id_salt("snapshot-name")
                            .desired_width(260.0),
                    );
                    self.remember("snapshot-name", name.rect);
                });
                ui.add_space(12.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let cancel = ui.button("Cancel");
                    self.remember("cancel-snapshot", cancel.rect);
                    if cancel.clicked() {
                        self.snapshot_open = false;
                    }
                    let ready = !self.snapshot_name.trim().is_empty();
                    let create = ui.add_enabled(ready, egui::Button::new("Create"));
                    self.remember("create-snapshot", create.rect);
                    if create.clicked() {
                        self.create_named_snapshot();
                    }
                });
            });
        ctx.move_to_top(egui::LayerId::new(egui::Order::Debug, modal_id));
        if response.should_close() {
            self.snapshot_open = false;
        }
    }
}
