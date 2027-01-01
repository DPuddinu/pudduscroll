use eframe::egui;

use super::MENU_PAD_X;
#[cfg(windows)]
use super::chrome::{caption_buttons, caption_drag, paint_caption_icon};
use super::chrome::{caption_lead, caption_reserve};
use crate::ui::{BG, MENU_H, PudduScrollApp, TEXT};

const TITLE_BAR_PAD: i8 = 4;

enum MenuAction {
    NewCarousel,
    Settings,
    Quit,
    About,
}

fn menu_chrome_style(style: &mut egui::Style) {
    egui::menu::menu_style(style);
    style.visuals.menu_corner_radius = egui::CornerRadius::ZERO;
    let radius = egui::CornerRadius::ZERO;
    style.visuals.widgets.noninteractive.corner_radius = radius;
    style.visuals.widgets.inactive.corner_radius = radius;
    style.visuals.widgets.hovered.corner_radius = radius;
    style.visuals.widgets.active.corner_radius = radius;
    style.visuals.widgets.open.corner_radius = radius;
}

fn apply_menu_spacing(
    style: &mut egui::Style,
    button_padding: egui::Vec2,
    item_spacing: egui::Vec2,
) {
    menu_chrome_style(style);
    style.spacing.button_padding = button_padding;
    style.spacing.item_spacing = item_spacing;
}

fn menu_bar_style(style: &mut egui::Style) {
    apply_menu_spacing(style, egui::vec2(MENU_PAD_X, 0.0), egui::vec2(0.0, 0.0));
}

fn menu_chip_width(ui: &egui::Ui, label: &str) -> f32 {
    let font_id = ui.style().text_styles[&egui::TextStyle::Button].clone();
    let width = ui
        .ctx()
        .fonts_mut(|fonts| fonts.layout(label.to_owned(), font_id, TEXT, f32::INFINITY))
        .size()
        .x;
    width + MENU_PAD_X * 2.0
}

fn title_menu_button<R>(
    ui: &mut egui::Ui,
    label: &str,
    row_h: f32,
    body: impl FnOnce(&mut egui::Ui) -> R,
) -> (egui::Response, Option<egui::InnerResponse<R>>) {
    let chip_w = menu_chip_width(ui, label);
    let mut menu = None;
    ui.allocate_ui_with_layout(
        egui::vec2(chip_w, row_h),
        egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
        |ui| {
            menu = Some(
                egui::menu::MenuButton::from_button(
                    egui::Button::new(egui::RichText::new(label).color(TEXT))
                        .min_size(egui::vec2(chip_w, row_h)),
                )
                .ui(ui, body),
            );
        },
    );
    menu.unwrap_or_else(|| {
        let response = ui.allocate_response(egui::vec2(0.0, row_h), egui::Sense::hover());
        (response, None)
    })
}

fn menu_item_style(style: &mut egui::Style) {
    apply_menu_spacing(style, egui::vec2(14.0, 6.0), egui::vec2(0.0, 2.0));
}

impl PudduScrollApp {
    pub(in crate::ui) fn menu_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let mut action = None;
        let chrome = egui::Frame::new()
            .fill(BG)
            .inner_margin(egui::Margin::same(TITLE_BAR_PAD));
        let menu = egui::MenuBar::new()
            .style(menu_bar_style)
            .config(egui::menu::MenuConfig::new().style(menu_item_style));
        egui::Panel::top("app-menu")
            .exact_size(MENU_H)
            .resizable(false)
            .show_separator_line(true)
            .frame(chrome)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                let bar = ui.max_rect();
                let reserved = caption_reserve();
                let lead = caption_lead();
                let mut menu_left = bar.left() + lead;
                let mut menu_right = menu_left;
                let menu_rect = egui::Rect::from_min_max(
                    egui::pos2(bar.left() + lead, bar.top()),
                    egui::pos2(bar.right() - reserved, bar.bottom()),
                );
                let row_h = menu_rect.height();
                let mut menu_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt("menu-items")
                        .max_rect(menu_rect)
                        .layout(
                            egui::Layout::left_to_right(egui::Align::Center)
                                .with_cross_align(egui::Align::Center),
                        ),
                );
                menu_ui.set_clip_rect(menu_rect);
                menu_ui.style_mut().spacing.interact_size.y = row_h;
                menu.ui(&mut menu_ui, |ui| {
                    let (file, _) = title_menu_button(ui, "File", row_h, |ui| {
                        if ui
                            .button(egui::RichText::new("New carousel").color(TEXT))
                            .clicked()
                        {
                            action = Some(MenuAction::NewCarousel);
                            ui.close();
                        }
                        if ui
                            .button(egui::RichText::new("Settings").color(TEXT))
                            .clicked()
                        {
                            action = Some(MenuAction::Settings);
                            ui.close();
                        }
                        ui.separator();
                        if ui.button(egui::RichText::new("Quit").color(TEXT)).clicked() {
                            action = Some(MenuAction::Quit);
                            ui.close();
                        }
                    });
                    let (help, _) = title_menu_button(ui, "Help", row_h, |ui| {
                        if ui
                            .button(egui::RichText::new("About").color(TEXT))
                            .clicked()
                        {
                            action = Some(MenuAction::About);
                            ui.close();
                        }
                    });
                    menu_left = file.rect.left();
                    menu_right = file.rect.right().max(help.rect.right());
                });
                #[cfg(windows)]
                {
                    paint_caption_icon(ui, bar);
                    let buttons = egui::Rect::from_min_max(
                        egui::pos2(bar.right() - reserved, bar.top()),
                        bar.right_bottom(),
                    );
                    caption_buttons(ui, buttons);
                    let leading = egui::Rect::from_min_max(
                        bar.left_top(),
                        egui::pos2(menu_left, bar.bottom()),
                    );
                    if leading.width() > 0.0 {
                        caption_drag(ui, leading, "caption-drag-lead");
                    }
                    let drag = egui::Rect::from_min_max(
                        egui::pos2(menu_right, bar.top()),
                        egui::pos2(buttons.left(), bar.bottom()),
                    );
                    if drag.width() > 0.0 {
                        caption_drag(ui, drag, "caption-drag-gap");
                    }
                }
                #[cfg(not(windows))]
                let _ = (menu_left, menu_right);
            });
        match action {
            Some(MenuAction::NewCarousel) => self.new_carousel(ctx),
            Some(MenuAction::Settings) => self.open_settings(),
            Some(MenuAction::Quit) => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Some(MenuAction::About) => self.about_open = true,
            None => {}
        }
    }
}
