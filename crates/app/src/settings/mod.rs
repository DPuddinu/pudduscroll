use std::path::{Path, PathBuf};

use eframe::egui::{Key, KeyboardShortcut, Modifiers};
use pudduscroll_core::ExportFormat;

use crate::library::library_directory;

mod commands;
mod persistence;
mod shortcuts;
#[cfg(test)]
mod tests;

pub use commands::Command;
pub use shortcuts::{normalize_shortcut, redo_alias, shortcut_rank};

use commands::COUNT;

pub const QUALITY_MIN: u8 = 0;
pub const QUALITY_MAX: u8 = 100;
pub const DEFAULT_RAIL_WEIGHTS: [f32; 2] = [0.28 / 0.74, 0.46 / 0.74];
pub const DEFAULT_LIBRARY_WIDTH: f32 = 240.0;
pub const MIN_LIBRARY_WIDTH: f32 = 180.0;
pub const MAX_LIBRARY_WIDTH: f32 = 420.0;
pub const DEFAULT_LIBRARY_THUMB_SIZE: f32 = 104.0;
pub const MIN_LIBRARY_THUMB_SIZE: f32 = 64.0;
pub const MAX_LIBRARY_THUMB_SIZE: f32 = 220.0;

#[derive(Clone, Debug, PartialEq)]
pub struct AppSettings {
    pub quality: u8,
    pub format: ExportFormat,
    pub folder: Option<PathBuf>,
    pub rail: [f32; 2],
    pub library_open: bool,
    pub library_width: f32,
    pub library_thumb_size: f32,
    bindings: [KeyboardShortcut; COUNT],
}

impl Default for AppSettings {
    fn default() -> Self {
        let mut bindings = [KeyboardShortcut::new(Modifiers::NONE, Key::A); COUNT];
        for command in Command::ALL {
            bindings[command.index()] = command.default_shortcut();
        }
        Self {
            quality: 90,
            format: ExportFormat::Jpeg,
            folder: None,
            rail: DEFAULT_RAIL_WEIGHTS,
            library_open: false,
            library_width: DEFAULT_LIBRARY_WIDTH,
            library_thumb_size: DEFAULT_LIBRARY_THUMB_SIZE,
            bindings,
        }
    }
}

impl AppSettings {
    #[must_use]
    pub fn load() -> Self {
        Self::load_from(&library_directory().join("settings.txt"))
    }

    #[must_use]
    pub fn load_from(path: &Path) -> Self {
        let Ok(text) = crate::disk::read_to_string(path) else {
            return Self::default();
        };
        Self::parse(&text)
    }

    pub fn save(&self) -> Result<(), String> {
        let root = library_directory();
        crate::disk::create_dir_all(&root).map_err(|error| error.to_string())?;
        self.save_to(&root.join("settings.txt"))
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            crate::disk::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        let temporary = path.with_extension("txt.tmp");
        crate::disk::write(&temporary, self.encode()).map_err(|error| error.to_string())?;
        let _ = crate::disk::remove_file(path);
        crate::disk::rename(&temporary, path).map_err(|error| error.to_string())?;
        crate::disk::sync();
        Ok(())
    }

    #[must_use]
    pub fn binding(&self, command: Command) -> KeyboardShortcut {
        self.bindings[command.index()]
    }

    #[must_use]
    pub fn owner(&self, shortcut: KeyboardShortcut) -> Option<Command> {
        let shortcut = normalize_shortcut(shortcut);
        Command::ALL
            .into_iter()
            .find(|command| self.binding(*command) == shortcut)
    }

    pub fn assign(&mut self, command: Command, shortcut: KeyboardShortcut) -> Result<(), Command> {
        if !command.rebindable() {
            return Err(command);
        }
        let shortcut = normalize_shortcut(shortcut);
        if let Some(owner) = self.owner(shortcut)
            && owner != command
        {
            return Err(owner);
        }
        self.bindings[command.index()] = shortcut;
        Ok(())
    }
}
