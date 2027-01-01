use std::time::Duration;

use eframe::egui;

use super::{PudduScrollApp, Route};

mod chrome;
mod editor;
mod menu;

const MENU_PAD_X: f32 = 7.0;

impl eframe::App for PudduScrollApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        crate::color::note_display(frame);
        #[cfg(windows)]
        chrome::round_window(frame);
        self.painted = self.painted.wrapping_add(1);
        let ctx = ui.ctx().clone();
        let window = ui.max_rect();
        self.poll_jobs(&ctx);
        self.poll_library_import(&ctx);
        self.refresh_paste_offer(&ctx);
        self.menu_bar(ui, &ctx);
        if !self.library_ready {
            let full = ui.available_rect_before_wrap();
            super::skeleton::home(ui, full);
            self.show_toasts(&ctx);
            chrome::window_resize(ui, window);
            return;
        }
        self.handle_keys(&ctx);
        self.widgets.clear();
        let full = ui.available_rect_before_wrap();
        if self.settings_open {
            self.settings_screen(ui, full);
        } else {
            let action = if self.route == Route::Home {
                self.home_screen(ui, full)
            } else {
                self.editor_screen(ui, full);
                None
            };
            if let Some(action) = action {
                self.apply_home(&action, &ctx);
            }
            self.create_modal(&ctx);
            self.snapshot_modal(&ctx);
            self.link_modal(&ctx);
            self.export_modal(&ctx);
            self.overwrite_modal(&ctx);
            self.confirm_modal(&ctx);
        }
        self.about_modal(&ctx);
        self.update_modal(&ctx);
        if self.sharing || self.importing {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        self.show_toasts(&ctx);
        chrome::window_resize(ui, window);
    }

    fn on_exit(&mut self) {
        self.refresh_open_carousel_cover();
        self.flush_store();
    }
}
