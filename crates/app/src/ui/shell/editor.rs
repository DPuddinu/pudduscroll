use eframe::egui;

use crate::ui::rail::RailFace;
use crate::ui::{
    ACCENT, BG, MUTED, PANEL, PudduScrollApp, RAIL_DOCK_BELOW, RAIL_ICON_W, RAIL_W, Route,
    TOOLBAR_H,
};

impl PudduScrollApp {
    pub(in crate::ui) fn editor_screen(&mut self, ui: &mut egui::Ui, full: egui::Rect) {
        let chrome = egui::Frame::new()
            .fill(PANEL)
            .inner_margin(egui::Margin::symmetric(12, 6));
        egui::Panel::top("toolbar")
            .exact_size(TOOLBAR_H)
            .resizable(false)
            .show_separator_line(false)
            .frame(chrome)
            .show(ui, |ui| self.toolbar(ui));
        if self.route == Route::Home {
            return;
        }
        let compact = full.width() < RAIL_DOCK_BELOW;
        let rail_w = if compact {
            RAIL_ICON_W.min(full.width())
        } else {
            RAIL_W
        };
        let rail_rect = egui::Rect::from_min_max(
            egui::pos2(full.right() - rail_w, full.top() + TOOLBAR_H),
            full.right_bottom(),
        );
        let is_carousel = matches!(self.route, Route::Carousel(_));
        let (lib_w, lib_resize_cursor) =
            self.update_photo_library_layout(ui, full, rail_rect, is_carousel);
        let docked_lib_w = if compact { 0.0 } else { lib_w };
        let editor_rect = egui::Rect::from_min_max(
            egui::pos2(full.left() + docked_lib_w, rail_rect.top()),
            egui::pos2(rail_rect.left(), full.bottom()),
        );
        let mut editor_ui = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("editor")
                .max_rect(editor_rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        editor_ui.set_clip_rect(editor_rect);
        editor_ui.painter().rect_filled(editor_rect, 0.0, BG);
        self.editor(&mut editor_ui, editor_rect);
        self.remember("editor", editor_rect);
        if is_carousel && lib_w > 2.0 {
            let lib_rect = egui::Rect::from_min_max(
                egui::pos2(full.left(), rail_rect.top()),
                egui::pos2(full.left() + lib_w, full.bottom()),
            );
            self.paint_photo_library(ui, lib_rect);
        }
        if lib_resize_cursor {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        if is_carousel {
            self.paint_library_edge_toggle(ui, editor_rect);
            self.paint_library_drag_overlay(ui.ctx(), editor_rect);
        }
        if compact && self.rail_open {
            let overlay_w = RAIL_W.min((editor_rect.width() - 24.0).max(1.0));
            let overlay = egui::Rect::from_min_max(
                egui::pos2(rail_rect.left() - overlay_w, rail_rect.top()),
                egui::pos2(rail_rect.left(), full.bottom()),
            );
            self.paint_rail(ui, overlay, RailFace::Panel);
        }
        let face = if compact {
            RailFace::Icons
        } else {
            RailFace::Wide
        };
        self.paint_rail(ui, rail_rect, face);
        self.apply_crop_click(ui.ctx(), editor_rect);
    }

    fn update_photo_library_layout(
        &mut self,
        ui: &mut egui::Ui,
        full: egui::Rect,
        rail_rect: egui::Rect,
        is_carousel: bool,
    ) -> (f32, bool) {
        let anim_t = if is_carousel {
            ui.ctx().animate_bool_with_time(
                egui::Id::unique("photo-library-open"),
                self.settings.library_open,
                0.18,
            )
        } else {
            0.0
        };
        let max_lib_w = (rail_rect.left() - full.left() - 120.0).max(0.0);
        let mut lib_w = (self.settings.library_width * anim_t).min(max_lib_w);
        if !(is_carousel && self.settings.library_open && anim_t > 0.95) {
            self.library_resizing = false;
            return (lib_w, false);
        }
        let resize_rect = egui::Rect::from_min_max(
            egui::pos2(full.left() + lib_w - 4.0, rail_rect.top()),
            egui::pos2(full.left() + lib_w + 4.0, full.bottom()),
        );
        let resize_res = ui
            .interact(
                resize_rect,
                egui::Id::unique("photo-library-resize"),
                egui::Sense::drag(),
            )
            .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
        let was_resizing = self.library_resizing;
        let active = resize_res.dragged() || resize_res.is_pointer_button_down_on();
        if resize_res.dragged() {
            let delta = resize_res.drag_delta().x;
            self.settings.library_width = (self.settings.library_width + delta).clamp(
                crate::settings::MIN_LIBRARY_WIDTH,
                crate::settings::MAX_LIBRARY_WIDTH,
            );
            lib_w = (self.settings.library_width * anim_t).min(max_lib_w);
        }
        let mut cursor = resize_res.hovered() || self.library_resizing;
        if active {
            self.library_resizing = true;
            cursor = true;
        } else {
            self.library_resizing = false;
            if was_resizing {
                let _ = self.settings.save();
            }
        }
        (lib_w, cursor)
    }

    fn paint_library_edge_toggle(&mut self, ui: &mut egui::Ui, editor_rect: egui::Rect) {
        let tab_rect = egui::Rect::from_min_size(
            egui::pos2(editor_rect.left(), editor_rect.center().y - 24.0),
            egui::vec2(16.0, 48.0),
        );
        let tab_res = ui
            .interact(
                tab_rect,
                egui::Id::unique("photo-library-edge-toggle"),
                egui::Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let painter = ui.painter();
        painter.rect_filled(
            tab_rect,
            egui::CornerRadius {
                nw: 0,
                ne: 4,
                sw: 0,
                se: 4,
            },
            PANEL,
        );
        let arrow = if self.settings.library_open {
            "‹"
        } else {
            "›"
        };
        painter.text(
            tab_rect.center(),
            egui::Align2::CENTER_CENTER,
            arrow,
            egui::FontId::proportional(14.0),
            if tab_res.hovered() { ACCENT } else { MUTED },
        );
        if tab_res.clicked() {
            self.settings.library_open = !self.settings.library_open;
            let _ = self.settings.save();
        }
    }
}
