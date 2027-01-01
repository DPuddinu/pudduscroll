use eframe::egui;

use crate::ui::draw::{dialog_frame, dialog_width, short_name};
use crate::ui::{ACCENT, Confirm, INK, PudduScrollApp, Route};

struct ConfirmCopy {
    title: &'static str,
    body: String,
    action: &'static str,
}

impl PudduScrollApp {
    pub(in crate::ui) fn confirm_modal(&mut self, ctx: &egui::Context) {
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
}
