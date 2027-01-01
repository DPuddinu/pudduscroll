mod cards;

use eframe::egui;
use pudduscroll_core::AspectRatio;

use crate::ui::draw::section_scroll;
use crate::ui::{
    ACCENT, BG, COVER_EMPTY, Confirm, HOME_NAV_W, HOME_STACK_BELOW, HomeAction, HomeSection, MUTED,
    PANEL, PudduScrollApp, Route, SELECT_BG, TEXT,
};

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
