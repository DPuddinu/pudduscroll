use eframe::egui;

use crate::settings::{Command, normalize_shortcut, redo_alias, shortcut_rank};
use crate::ui::{PudduScrollApp, Route};

impl PudduScrollApp {
    pub(in crate::ui) fn new_carousel(&mut self, ctx: &egui::Context) {
        let id = self.library.create_carousel();
        self.rebind = None;
        self.settings_open = false;
        self.about_open = false;
        self.note_geometry();
        self.enter(Route::Carousel(id), ctx);
        self.selected = self
            .layout()
            .and_then(|layout| layout.frames.first().map(|frame| frame.id));
        self.edit_frame = self.selected.is_some();
    }

    pub(in crate::ui) fn capture_rebind(&mut self, ctx: &egui::Context) -> bool {
        let Some(command) = self.rebind else {
            return false;
        };
        let pressed = ctx.input(|input| {
            input.events.iter().find_map(|event| match event {
                egui::Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    modifiers,
                    ..
                } => Some((*key, *modifiers)),
                _ => None,
            })
        });
        let Some((key, modifiers)) = pressed else {
            return true;
        };
        ctx.input_mut(|input| {
            input.consume_key(modifiers, key);
        });
        if modifier_key(key) {
            return true;
        }
        if key == egui::Key::Escape && modifiers.is_none() {
            self.rebind = None;
            return true;
        }
        let shortcut = normalize_shortcut(egui::KeyboardShortcut::new(modifiers, key));
        match self.settings.assign(command, shortcut) {
            Ok(()) => {
                self.rebind = None;
                self.save_settings();
            }
            Err(owner) => {
                let label = owner.label();
                self.toast(format!("Used by {label}"));
            }
        }
        true
    }

    pub(in crate::ui) fn dispatch_shortcuts(&mut self, ctx: &egui::Context) -> bool {
        let mut ready: Vec<Command> = Command::ALL
            .into_iter()
            .filter(|command| *command != Command::Paste && self.command_available(*command))
            .collect();
        ready.sort_by_key(|command| {
            std::cmp::Reverse(shortcut_rank(self.settings.binding(*command)))
        });
        for command in ready {
            let shortcut = self.settings.binding(command);
            if ctx.input_mut(|input| input.consume_shortcut(&shortcut)) {
                self.apply_command(command, ctx);
                return true;
            }
        }
        let alias = redo_alias();
        if self.command_available(Command::Redo)
            && self.settings.binding(Command::Redo) != alias
            && self.settings.owner(alias).is_none()
            && ctx.input_mut(|input| input.consume_shortcut(&alias))
        {
            self.apply_command(Command::Redo, ctx);
            return true;
        }
        false
    }

    fn command_available(&self, command: Command) -> bool {
        if self.rebind.is_some() {
            return false;
        }
        let editor = !matches!(self.route, Route::Home) && !self.settings_open;
        let modal = self.modal_open();
        match command {
            Command::NewCarousel | Command::Settings => !modal,
            Command::Undo | Command::Redo | Command::Delete => editor,
            Command::Home => !modal && (self.settings_open || !matches!(self.route, Route::Home)),
            Command::Paste => false,
            Command::Export | Command::AddCanvas | Command::AddFrame | Command::ToggleGrid => {
                editor && !modal && self.editor_command_ready(command)
            }
        }
    }

    fn editor_command_ready(&self, command: Command) -> bool {
        match command {
            Command::Export => !self.exporting && self.has_photo(),
            Command::AddCanvas => self.layout().is_some() && self.active_canvas.is_some(),
            Command::AddFrame | Command::ToggleGrid => self.layout().is_some(),
            _ => false,
        }
    }

    fn modal_open(&self) -> bool {
        self.export_open
            || self.link_open
            || self.create_open
            || self.about_open
            || self.overwrite_dir.is_some()
            || self.confirm.is_some()
            || self.update_offer.is_some()
    }

    fn apply_command(&mut self, command: Command, ctx: &egui::Context) {
        match command {
            Command::NewCarousel => self.new_carousel(ctx),
            Command::Settings => self.toggle_settings(),
            Command::Export => self.open_export(),
            Command::Undo => {
                if self.crop_session.take().is_some() {
                    self.crop_press = None;
                    self.status = "Crop canceled".to_string();
                } else {
                    self.undo_edit(ctx);
                }
            }
            Command::Redo => {
                self.crop_session = None;
                self.crop_press = None;
                self.redo_edit(ctx);
            }
            Command::Delete => self.delete_selection(),
            Command::AddFrame => self.add_frame_command(),
            Command::AddCanvas => self.add_canvas_command(),
            Command::ToggleGrid => self.show_grid = !self.show_grid,
            Command::Home => {
                self.rebind = None;
                self.settings_open = false;
                if !matches!(self.route, Route::Home) {
                    self.go_home();
                }
            }
            Command::Paste => self.paste_clipboard(ctx),
        }
    }

    pub(in crate::ui) fn add_frame_command(&mut self) {
        let Some(count) = self.layout().map(|layout| layout.canvas_count) else {
            return;
        };
        let canvas = self
            .active_canvas
            .filter(|index| *index < count)
            .unwrap_or(0);
        self.checkpoint();
        let id = self.layout_mut().map(|layout| layout.add_frame(canvas));
        if let Some(id) = id {
            self.selected = Some(id);
            self.edit_frame = true;
            self.note_geometry();
        }
    }

    pub(in crate::ui) fn add_canvas_command(&mut self) {
        self.add_canvas_beside(true);
    }

    pub(in crate::ui) fn add_canvas_beside(&mut self, to_the_right: bool) {
        let Some(count) = self.layout().map(|layout| layout.canvas_count) else {
            return;
        };
        if count == 0 || count >= pudduscroll_core::MAX_CANVASES {
            return;
        }
        let active = self
            .active_canvas
            .filter(|index| *index < count)
            .unwrap_or(0);
        let index = if to_the_right { active + 1 } else { active };
        self.checkpoint();
        let added = self
            .layout_mut()
            .is_some_and(|layout| layout.insert_canvas(index));
        if !added {
            return;
        }
        if self.preview_index >= index {
            self.preview_index += 1;
        }
        self.active_canvas = Some(if to_the_right { active } else { active + 1 });
        self.reveal_canvas = Some(index);
        self.note_geometry();
    }
}

fn modifier_key(key: egui::Key) -> bool {
    matches!(
        key,
        egui::Key::ShiftLeft
            | egui::Key::ShiftRight
            | egui::Key::ControlLeft
            | egui::Key::ControlRight
            | egui::Key::AltLeft
            | egui::Key::AltRight
            | egui::Key::SuperLeft
            | egui::Key::SuperRight
    )
}
