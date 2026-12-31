use eframe::egui;
use pudduscroll_core::AspectRatio;

use super::card::{self, CARD_INNER_W, Card, control_row_h};
use super::draw::{counted, section_scroll};
use super::{
    ACCENT, BG, CANVAS_BG, COVER_EMPTY, Confirm, HOME_NAV_W, HOME_STACK_BELOW, HomeAction,
    HomeSection, MUTED, PANEL, PudduScrollApp, Route, SELECT_BG, TEXT,
};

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
    pub(super) fn home_screen(
        &mut self,
        ui: &mut egui::Ui,
        full: egui::Rect,
    ) -> Option<HomeAction> {
        ui.painter().rect_filled(full, 0.0, BG);
        let stacked = full.width() < HOME_STACK_BELOW;
        let (nav_rect, main_rect) = if stacked {
            let nav_h = 52.0;
            (
                egui::Rect::from_min_max(
                    full.left_top(),
                    egui::pos2(full.right(), full.top() + nav_h),
                ),
                egui::Rect::from_min_max(
                    egui::pos2(full.left(), full.top() + nav_h),
                    full.right_bottom(),
                ),
            )
        } else {
            let nav_rect = egui::Rect::from_min_max(
                full.left_top(),
                egui::pos2(full.left() + HOME_NAV_W, full.bottom()),
            );
            let main_rect = egui::Rect::from_min_max(
                egui::pos2(nav_rect.right(), full.top()),
                full.right_bottom(),
            );
            (nav_rect, main_rect)
        };
        ui.painter().rect_filled(nav_rect, 0.0, PANEL);
        self.home_nav(ui, nav_rect, stacked);
        let mut action = None;
        let mut main = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("home-main")
                .max_rect(main_rect.shrink(16.0))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        match self.home_section {
            HomeSection::Carousels => {
                if let Some(next) = self.home_carousels(&mut main) {
                    action = Some(next);
                }
            }
            HomeSection::Templates => {
                if let Some(next) = self.home_templates(&mut main) {
                    action = Some(next);
                }
            }
        }
        if self.name_dirty {
            self.name_dirty = false;
            self.persist();
        }
        action
    }

    fn home_nav(&mut self, ui: &mut egui::Ui, rect: egui::Rect, stacked: bool) {
        let mut nav = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("home-nav")
                .max_rect(rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        if stacked {
            nav.add_space(8.0);
            nav.horizontal(|ui| {
                ui.add_space(12.0);
                let gap = 8.0;
                let width = ((ui.available_width() - 12.0 - gap) * 0.5).max(1.0);
                ui.spacing_mut().item_spacing.x = gap;
                for (section, label, id) in [
                    (HomeSection::Carousels, "Carousels", "nav-carousels"),
                    (HomeSection::Templates, "Templates", "nav-templates"),
                ] {
                    ui.allocate_ui_with_layout(
                        egui::vec2(width, 36.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_min_width(width);
                            self.home_nav_item(ui, section, label, id);
                        },
                    );
                }
            });
            return;
        }
        nav.add_space(16.0);
        nav.horizontal(|ui| {
            ui.add_space(12.0);
            ui.vertical(|ui| {
                ui.set_width((ui.available_width() - 12.0).max(1.0));
                ui.spacing_mut().item_spacing = egui::vec2(0.0, 4.0);
                self.home_nav_item(ui, HomeSection::Carousels, "Carousels", "nav-carousels");
                self.home_nav_item(ui, HomeSection::Templates, "Templates", "nav-templates");
            });
        });
    }

    fn home_nav_item(&mut self, ui: &mut egui::Ui, section: HomeSection, label: &str, id: &str) {
        let selected = self.home_section == section;
        let width = ui.available_width().max(1.0);
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(width, 36.0), egui::Sense::click());
        response
            .clone()
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if selected {
            ui.painter().rect_filled(rect, 6.0, SELECT_BG);
        } else if response.hovered() {
            ui.painter().rect_filled(rect, 6.0, COVER_EMPTY);
        }
        let color = if selected { ACCENT } else { TEXT };
        ui.painter().text(
            rect.left_center() + egui::vec2(12.0, 0.0),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(14.0),
            color,
        );
        self.remember(id, rect);
        if response.clicked() {
            self.home_section = section;
        }
    }

    fn home_carousels(&mut self, ui: &mut egui::Ui) -> Option<HomeAction> {
        let mut action = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.heading("Carousels");
            let import = ui.add_enabled(!self.importing, egui::Button::new("Import"));
            self.remember("import-carousel", import.rect);
            if import.clicked() {
                self.import_package();
            }
            let new = ui.button("New");
            self.remember("new-carousel", new.rect);
            if new.clicked() {
                self.new_carousel(ui.ctx());
            }
        });
        ui.add_space(8.0);
        let carousel_count = self.library.carousels.len();
        section_scroll(ui, "carousels").show(ui, |ui| {
            if carousel_count == 0 {
                ui.label(egui::RichText::new("No carousels yet.").color(MUTED));
                ui.add_space(8.0);
                let browse = ui.button("Browse templates");
                self.remember("browse-templates", browse.rect);
                if browse.clicked() {
                    self.home_section = HomeSection::Templates;
                }
                return;
            }
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(12.0, 12.0);
                for index in (0..carousel_count).rev() {
                    if let Some(next) = self.carousel_card(ui, index) {
                        action = Some(next);
                    }
                }
            });
        });
        action
    }

    fn home_templates(&mut self, ui: &mut egui::Ui) -> Option<HomeAction> {
        let mut action = None;
        ui.horizontal(|ui| {
            ui.heading("Templates");
            let response = ui.button("New template");
            self.remember("new-template", response.rect);
            if response.clicked() {
                self.create_name = "Template".to_string();
                self.create_ratio = AspectRatio::FOUR_FIVE;
                self.create_open = true;
            }
        });
        ui.add_space(8.0);
        if self.library.templates.is_empty() {
            ui.label(egui::RichText::new("No templates yet.").color(MUTED));
        }
        let template_count = self.library.templates.len();
        section_scroll(ui, "templates").show(ui, |ui| {
            let row = egui::vec2(
                ui.available_size_before_wrap().x,
                ui.spacing().interact_size.y,
            );
            ui.allocate_ui_with_layout(
                row,
                egui::Layout::left_to_right(egui::Align::Min).with_main_wrap(true),
                |ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(12.0, 12.0);
                    for index in 0..template_count {
                        if let Some(next) = self.template_card(ui, index) {
                            action = Some(next);
                        }
                    }
                },
            );
        });
        action
    }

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

    pub(super) fn template_card(&mut self, ui: &mut egui::Ui, index: usize) -> Option<HomeAction> {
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

    pub(super) fn carousel_card(&mut self, ui: &mut egui::Ui, index: usize) -> Option<HomeAction> {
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

    pub(super) fn apply_home(&mut self, action: &HomeAction, ctx: &egui::Context) {
        match *action {
            HomeAction::OpenTemplate(id) => {
                if let Some(carousel_id) = self.library.instantiate(id) {
                    self.note_geometry();
                    self.enter(Route::Carousel(carousel_id), ctx);
                }
            }
            HomeAction::EditTemplate(id) => self.enter(Route::Template(id), ctx),
            HomeAction::DeleteTemplate(id) => {
                self.confirm = Some(Confirm::DeleteTemplate(id));
            }
            HomeAction::OpenCarousel(id) => self.enter(Route::Carousel(id), ctx),
            HomeAction::DuplicateCarousel(id) => {
                self.library.duplicate_carousel(id);
                self.note_geometry();
            }
            HomeAction::DeleteCarousel(id) => {
                self.confirm = Some(Confirm::DeleteCarousel(id));
            }
            HomeAction::MakeTemplate(id) => {
                if let Some(template_id) = self.library.template_from_carousel(id) {
                    self.note_geometry();
                    self.enter(Route::Template(template_id), ctx);
                }
            }
        }
    }

    pub(super) fn create_template(&mut self, ctx: &egui::Context) {
        let name = self.create_name.trim().to_string();
        if name.is_empty() {
            self.toast("Name the template");
            return;
        }
        let ratio = self.create_ratio;
        let cover = crate::library::blank_template_cover();
        let id = self.library.create_template(name, ratio, cover);
        self.create_open = false;
        self.note_geometry();
        self.enter(Route::Template(id), ctx);
        self.status = String::new();
    }
}
