use eframe::egui;
use pudduscroll_core::{Flip, FrameId, Turn};

use super::icon_square;
use crate::ui::draw::{Glyph, section_scroll};
use crate::ui::history::HistoryKind;
use crate::ui::{Confirm, PudduScrollApp, Route};

impl PudduScrollApp {
    pub(in crate::ui) fn photo_panel(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.heading("Photo");
        if matches!(self.route, Route::Template(_)) {
            ui.label("Frames stay empty in a template.");
            return;
        }
        section_scroll(ui, "photo-scroll").show(ui, |ui| {
            let photo_ready = self.selected_has_photo();
            self.photo_border_controls(ui, photo_ready);
            ui.horizontal_wrapped(|ui| {
                self.photo_transform_buttons(ui, photo_ready);
                self.photo_carousel_buttons(ui, photo_ready);
            });
        });
    }

    pub(super) fn selected_has_photo(&self) -> bool {
        self.selected.is_some_and(|id| {
            self.layout()
                .and_then(|layout| layout.frame(id))
                .is_some_and(|frame| frame.photo.is_some())
        })
    }

    fn photo_border_controls(&mut self, ui: &mut egui::Ui, photo_ready: bool) {
        let border_edit = photo_ready
            .then_some(self.selected)
            .flatten()
            .and_then(|id| {
                self.layout().and_then(|layout| {
                    layout
                        .frame(id)
                        .map(|frame| (id, frame.border, frame.border_color))
                })
            });
        let Some((id, mut border, color)) = border_edit else {
            egui::Popup::close_id(ui.ctx(), egui::Id::unique("pudduscroll-border-color"));
            return;
        };
        let mut rgb = [color[0], color[1], color[2]];
        ui.label("Border");
        ui.horizontal(|ui| {
            ui.spacing_mut().slider_width = 96.0;
            let slider = ui.add(egui::Slider::new(&mut border, 0.0..=1.0).show_value(false));
            self.remember("border", slider.rect);
            let mut percent = (border * 100.0).round() as i32;
            let number = ui.add_sized(
                [48.0, ui.spacing().interact_size.y],
                egui::DragValue::new(&mut percent).range(0..=100).speed(1.0),
            );
            self.remember("border-value", number.rect);
            let number_changed = number.changed();
            if number_changed {
                border = (percent as f32 / 100.0).clamp(0.0, 1.0);
            }
            let (swatch_rect, color_changed) = border_color_picker(ui, &mut rgb);
            self.remember("border-color", swatch_rect);
            if slider.changed() || color_changed || number_changed {
                self.edit_coalesced(HistoryKind::Border(id.0));
                if let Some(layout) = self.layout_mut() {
                    layout.set_border(id, border);
                    layout.set_border_color(id, [rgb[0], rgb[1], rgb[2], 255]);
                }
                self.note_geometry();
            }
        });
    }

    fn apply_photo_edit(&mut self, id: FrameId, edit: impl FnOnce(&mut pudduscroll_core::Layout)) {
        if self
            .layout()
            .is_none_or(|layout| layout.frame(id).is_none_or(|frame| frame.photo.is_none()))
        {
            return;
        }
        self.checkpoint();
        if let Some(layout) = self.layout_mut() {
            edit(layout);
        }
        self.note_geometry();
    }

    fn photo_transform_buttons(&mut self, ui: &mut egui::Ui, photo_ready: bool) {
        for (key, tip, glyph, turn) in [
            (
                "rotate-ccw",
                "CCW 90",
                Glyph::RotateCcw,
                Turn::Counterclockwise,
            ),
            ("rotate-cw", "CW 90", Glyph::RotateCw, Turn::Clockwise),
        ] {
            let button = icon_square(ui, key, photo_ready, false, glyph).on_hover_text(tip);
            self.remember(key, button.rect);
            if button.clicked()
                && let Some(id) = self.selected
            {
                self.apply_photo_edit(id, |layout| layout.turn_photo(id, turn));
            }
        }
        let free = icon_square(
            ui,
            "rotate-free",
            photo_ready,
            self.free_rotate && photo_ready,
            Glyph::RotateFree,
        )
        .on_hover_text("Free");
        self.remember("rotate-free", free.rect);
        if free.clicked() {
            self.free_rotate = !self.free_rotate;
            if self.free_rotate {
                self.frame_rotate = false;
                self.status = "Drag the handle to rotate".to_string();
            }
        }
        for (key, tip, glyph, flip) in [
            (
                "flip-horizontal",
                "Flip horizontal",
                Glyph::FlipHorizontal,
                Flip::Horizontal,
            ),
            (
                "flip-vertical",
                "Flip vertical",
                Glyph::FlipVertical,
                Flip::Vertical,
            ),
        ] {
            let button = icon_square(ui, key, photo_ready, false, glyph).on_hover_text(tip);
            self.remember(key, button.rect);
            if button.clicked()
                && let Some(id) = self.selected
            {
                self.apply_photo_edit(id, |layout| layout.flip_photo(id, flip));
            }
        }
    }

    fn photo_carousel_buttons(&mut self, ui: &mut egui::Ui, photo_ready: bool) {
        let remove_photo = icon_square(
            ui,
            "remove-photo",
            photo_ready && matches!(self.route, Route::Carousel(_)),
            false,
            Glyph::Bin,
        )
        .on_hover_text("Remove photo");
        self.remember("remove-photo", remove_photo.rect);
        if remove_photo.clicked()
            && let Some(id) = self.selected
        {
            self.confirm = Some(Confirm::RemovePhoto(id));
        }
        let Route::Carousel(carousel_id) = self.route else {
            return;
        };
        let busy = self
            .selected
            .is_some_and(|id| self.loading.contains_key(&(carousel_id, id)));
        let from_link = ui.add_enabled(
            self.selected.is_some() && !busy,
            egui::Button::new("Paste from link"),
        );
        self.remember("from-link", from_link.rect);
        if from_link.clicked() {
            self.link_url.clear();
            self.link_open = true;
        }
        if self.paste_ready() {
            let paste = ui.button("Paste image");
            self.remember("paste-image", paste.rect);
            if paste.clicked() {
                self.paste_clipboard(ui.ctx());
            }
        }
    }
}

fn border_color_picker(ui: &mut egui::Ui, rgb: &mut [u8; 3]) -> (egui::Rect, bool) {
    let popup_id = egui::Id::unique("pudduscroll-border-color");
    let open = egui::Popup::is_id_open(ui.ctx(), popup_id);
    let (rect, response) = ui.allocate_exact_size(ui.spacing().interact_size, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let visuals = if open {
            &ui.visuals().widgets.open
        } else {
            ui.style().interact(&response)
        };
        let painted = rect.expand(visuals.expansion);
        ui.painter().rect_filled(
            painted.shrink(1.0),
            visuals.corner_radius,
            egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]),
        );
        ui.painter().rect_stroke(
            painted,
            visuals.corner_radius,
            egui::Stroke::new(1.0, visuals.bg_fill),
            egui::StrokeKind::Inside,
        );
    }
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let swatch_rect = response.rect;
    let mut swatch = response.interact_rect;
    if let Some(to_global) = ui.ctx().layer_transform_to_global(response.layer_id) {
        swatch = to_global * swatch;
    }
    let rail_left = ui.clip_rect().left();
    let anchor = egui::Rect::from_x_y_ranges(rail_left..=rail_left, swatch.y_range());
    let mut picked = egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
    let mut color_changed = false;
    egui::Popup::menu(&response)
        .id(popup_id)
        .anchor(anchor)
        .align(egui::RectAlign::LEFT_START)
        .align_alternatives(&[egui::RectAlign::LEFT, egui::RectAlign::LEFT_END])
        .gap(8.0)
        .width(275.0)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.spacing_mut().slider_width = 275.0;
            color_changed = egui::color_picker::color_picker_color32(
                ui,
                &mut picked,
                egui::color_picker::Alpha::Opaque,
            );
        });
    if color_changed {
        *rgb = [picked.r(), picked.g(), picked.b()];
    }
    (swatch_rect, color_changed)
}
