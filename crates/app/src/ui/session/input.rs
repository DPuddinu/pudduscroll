use std::sync::Arc;

use eframe::egui;

use crate::ui::{PudduScrollApp, Route};

impl PudduScrollApp {
    pub(in crate::ui) fn handle_keys(&mut self, ctx: &egui::Context) {
        if self.capture_rebind(ctx) || self.overwrite_dir.is_some() || self.confirm.is_some() {
            return;
        }
        if self.handle_crop_keys(ctx) {
            return;
        }
        let (paste_hit, pasted) =
            ctx.input_mut(|input| take_paste(input, self.paste_stamp.is_some()));
        if self.can_paste_frame(ctx) && paste_hit {
            self.paste_hit(ctx, pasted);
            return;
        }
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let ran = self.dispatch_shortcuts(ctx);
        if !ran && self.export_open {
            self.step_export_preview_keys(ctx);
        }
    }

    fn handle_crop_keys(&mut self, ctx: &egui::Context) -> bool {
        if self.crop_session.is_none() || self.export_open {
            return false;
        }
        let (enter, escape) = ctx.input_mut(|input| {
            (
                input.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
                input.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
            )
        });
        if enter {
            self.commit_crop_session();
            return true;
        }
        if escape {
            self.crop_session = None;
            self.status = "Crop canceled".to_string();
            return true;
        }
        false
    }

    fn can_paste_frame(&self, ctx: &egui::Context) -> bool {
        matches!(self.route, Route::Carousel(_))
            && self.selected.is_some()
            && self.crop_session.is_none()
            && !self.export_open
            && !self.link_open
            && !self.create_open
            && !self.settings_open
            && !ctx.text_edit_focused()
    }

    fn step_export_preview_keys(&mut self, ctx: &egui::Context) {
        let Some((_, count)) = self.metrics() else {
            return;
        };
        if ctx.input(|input| input.key_pressed(egui::Key::ArrowLeft)) && self.preview_index > 0 {
            self.preview_index -= 1;
        }
        if ctx.input(|input| input.key_pressed(egui::Key::ArrowRight))
            && self.preview_index + 1 < count
        {
            self.preview_index += 1;
        }
    }
}

#[cfg(test)]
fn take_frame_paste(input: &mut egui::InputState, has_image: bool) -> bool {
    take_paste(input, has_image).0
}

fn take_paste(
    input: &mut egui::InputState,
    has_image: bool,
) -> (bool, Option<Arc<egui::ColorImage>>) {
    let mut found = false;
    let mut image = None;
    input.events.retain(|event| {
        let hit = match event {
            egui::Event::PasteImage(pasted) => {
                image = Some(Arc::clone(pasted));
                true
            }
            egui::Event::Paste(_) => has_image,
            egui::Event::Key {
                key: egui::Key::V,
                modifiers,
                pressed: true,
                ..
            } => modifiers.matches_logically(egui::Modifiers::COMMAND),
            _ => false,
        };
        found |= hit;
        !hit
    });
    (found, image)
}

#[cfg(test)]
mod tests {
    use eframe::egui;

    use super::take_frame_paste;

    fn image_paste() -> egui::Event {
        egui::Event::PasteImage(std::sync::Arc::new(egui::ColorImage::filled(
            [1, 1],
            egui::Color32::WHITE,
        )))
    }

    #[test]
    fn copied_image_paste_is_taken_without_a_v_key() {
        let mut input = egui::InputState::default();
        input.events.push(image_paste());
        assert!(take_frame_paste(&mut input, false));
        assert_eq!(input.events.len(), 0);
    }

    #[test]
    fn copied_image_with_a_url_is_taken() {
        let mut input = egui::InputState::default();
        input
            .events
            .push(egui::Event::Paste("https://example.com/a.jpg".into()));
        assert!(take_frame_paste(&mut input, true));
        assert_eq!(input.events.len(), 0);
    }

    #[test]
    fn text_paste_without_an_image_is_left_alone() {
        let mut input = egui::InputState::default();
        input.events.push(egui::Event::Paste("hello".into()));
        assert!(!take_frame_paste(&mut input, false));
        assert_eq!(input.events.len(), 1);
    }
}
