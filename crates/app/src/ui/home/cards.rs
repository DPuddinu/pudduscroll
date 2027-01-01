use eframe::egui;

use crate::ui::card::{self, CARD_INNER_W, Card, control_row_h};
use crate::ui::draw::counted;
use crate::ui::{CANVAS_BG, COVER_EMPTY, HomeAction, MUTED, PudduScrollApp, TEXT};

fn left_label(ui: &mut egui::Ui, width: f32, height: f32, text: egui::RichText) {
    ui.allocate_ui_with_layout(
        egui::vec2(width, height),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_width(width);
            ui.add(egui::Label::new(text).truncate().selectable(false));
        },
    );
}

impl PudduScrollApp {
    fn ensure_cover(&mut self, ctx: &egui::Context, id: u64, cover: Option<&crate::library::Blob>) {
        if self.cover_textures.contains_key(&id) || self.cover_pending.contains_key(&id) {
            return;
        }
        let Some(cover) = cover else {
            return;
        };
        let proxy = cover.screen();
        self.queue_cover(id, proxy);
        ctx.request_repaint();
    }

    pub(in crate::ui) fn template_card(
        &mut self,
        ui: &mut egui::Ui,
        index: usize,
    ) -> Option<HomeAction> {
        let id = self.library.templates[index].id;
        let canvases = self.library.templates[index].layout.canvas_count;
        let frames = self.library.templates[index].layout.frames.len();
        let cover = self.library.templates[index].cover.clone();
        self.ensure_cover(ui.ctx(), id, Some(&cover));
        let image = self.cover_textures.get(&id).map(card::image_stamp);
        let loading = self.cover_pending.contains_key(&id);
        let mut action = None;
        let shown = Card {
            kind: "template",
            id,
            image,
            fill: COVER_EMPTY,
            loading,
            actions: true,
        }
        .show(ui, |ui| {
            let row_h = control_row_h(ui);
            let (changed, name_rect) = {
                let template = &mut self.library.templates[index];
                let response = ui.add_sized(
                    egui::vec2(CARD_INNER_W, row_h),
                    egui::TextEdit::singleline(&mut template.name)
                        .id_salt(("template-name", id))
                        .desired_width(CARD_INNER_W),
                );
                (response.changed(), response.rect)
            };
            self.remember(format!("template-name-{id}"), name_rect);
            if changed {
                self.name_dirty = true;
            }
            let meta_h = ui.text_style_height(&egui::TextStyle::Body);
            left_label(
                ui,
                CARD_INNER_W,
                meta_h,
                egui::RichText::new(format!(
                    "{} · {}",
                    counted(canvases, "canvas", "canvases"),
                    counted(frames, "frame", "frames")
                ))
                .color(MUTED),
            );
            ui.allocate_ui_with_layout(
                egui::vec2(CARD_INNER_W, row_h),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    let use_template = ui.button("Use");
                    self.remember(format!("template-use-{id}"), use_template.rect);
                    if use_template.clicked() {
                        action = Some(HomeAction::OpenTemplate(id));
                    }
                    let edit = ui.button("Edit");
                    self.remember(format!("template-edit-{id}"), edit.rect);
                    if edit.clicked() {
                        action = Some(HomeAction::EditTemplate(id));
                    }
                    let delete = ui.button("Delete");
                    self.remember(format!("template-delete-{id}"), delete.rect);
                    if delete.clicked() {
                        action = Some(HomeAction::DeleteTemplate(id));
                    }
                },
            );
        });
        self.remember(format!("template-open-{id}"), shown.cover);
        self.remember(format!("template-card-{id}"), shown.rect);
        if shown.opened {
            action = Some(HomeAction::EditTemplate(id));
        }
        action
    }

    pub(in crate::ui) fn carousel_card(
        &mut self,
        ui: &mut egui::Ui,
        index: usize,
    ) -> Option<HomeAction> {
        let id = self.library.carousels[index].id;
        let cover = self.library.carousels[index].cover.clone();
        self.ensure_cover(ui.ctx(), id, cover.as_ref());
        let canvases = self.library.carousels[index].layout.canvas_count;
        let frames = self.library.carousels[index].layout.frames.len();
        let image = self.cover_textures.get(&id).map(card::image_stamp);
        let loading = image.is_none() && self.cover_pending.contains_key(&id);
        let mut action = None;
        let shown = Card {
            kind: "carousel",
            id,
            image,
            fill: CANVAS_BG,
            loading,
            actions: false,
        }
        .show(ui, |ui| {
            let name_h = control_row_h(ui);
            let (changed, name_rect) = {
                let carousel = &mut self.library.carousels[index];
                let response = ui.add_sized(
                    egui::vec2(CARD_INNER_W, name_h),
                    egui::TextEdit::singleline(&mut carousel.name)
                        .id_salt(("carousel-name", id))
                        .desired_width(CARD_INNER_W),
                );
                (response.changed(), response.rect)
            };
            self.remember(format!("carousel-name-{id}"), name_rect);
            if changed {
                self.name_dirty = true;
            }
            let meta_h = ui.text_style_height(&egui::TextStyle::Body);
            let menu_side = meta_h;
            ui.allocate_ui_with_layout(
                egui::vec2(CARD_INNER_W, meta_h),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    let gap = 8.0;
                    ui.spacing_mut().item_spacing.x = gap;
                    let label_w = (CARD_INNER_W - menu_side - gap).max(1.0);
                    left_label(
                        ui,
                        label_w,
                        meta_h,
                        egui::RichText::new(format!(
                            "{} · {}",
                            counted(canvases, "canvas", "canvases"),
                            counted(frames, "frame", "frames")
                        ))
                        .color(MUTED),
                    );
                    let hot_id =
                        ui.make_persistent_id(egui::IdSalt::new(("carousel-menu-hot", id)));
                    let hot = ui.data(|data| data.get_temp::<bool>(hot_id).unwrap_or(false));
                    let t = ui.ctx().animate_bool_with_time(hot_id, hot, 0.18);
                    let color = MUTED.lerp_to_gamma(TEXT, t);
                    let (rect, response) = ui.allocate_exact_size(
                        egui::vec2(menu_side, menu_side),
                        egui::Sense::click(),
                    );
                    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "⋮",
                        egui::FontId::proportional(meta_h),
                        color,
                    );
                    let mut picked = None;
                    egui::Popup::menu(&response).show(|ui| {
                        if ui.button("Duplicate").clicked() {
                            picked = Some(HomeAction::DuplicateCarousel(id));
                            ui.close();
                        }
                        if ui.button("Delete").clicked() {
                            picked = Some(HomeAction::DeleteCarousel(id));
                            ui.close();
                        }
                        if ui.button("Make template").clicked() {
                            picked = Some(HomeAction::MakeTemplate(id));
                            ui.close();
                        }
                    });
                    if let Some(next) = picked {
                        action = Some(next);
                    }
                    let popup_id = egui::Popup::default_response_id(&response);
                    let next = response.hovered() || egui::Popup::is_id_open(ui.ctx(), popup_id);
                    ui.data_mut(|data| data.insert_temp(hot_id, next));
                    if next != hot {
                        ui.ctx().request_repaint();
                    }
                    self.remember(format!("carousel-menu-{id}"), response.rect);
                },
            );
        });
        self.remember(format!("carousel-open-{id}"), shown.cover);
        self.remember(format!("carousel-card-{id}"), shown.rect);
        if shown.opened {
            action = Some(HomeAction::OpenCarousel(id));
        }
        action
    }
}
