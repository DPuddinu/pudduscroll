use std::fmt::Write;
use std::path::PathBuf;

use pudduscroll_core::ExportFormat;

use super::shortcuts::{encode_shortcut, parse_shortcut};
use super::{
    AppSettings, Command, MAX_LIBRARY_THUMB_SIZE, MAX_LIBRARY_WIDTH, MIN_LIBRARY_THUMB_SIZE,
    MIN_LIBRARY_WIDTH, QUALITY_MAX,
};

impl AppSettings {
    pub(super) fn parse(text: &str) -> Self {
        let mut settings = Self::default();
        for line in text.lines() {
            let line = line.trim();
            if let Some((key, value)) = line.split_once(' ') {
                settings.parse_line(key, value.trim());
            }
        }
        settings
    }

    fn parse_line(&mut self, key: &str, value: &str) {
        if self.parse_library_line(key, value) {
            return;
        }
        match key {
            "quality" => {
                if let Ok(quality) = value.parse::<u8>() {
                    self.quality = quality.min(QUALITY_MAX);
                }
            }
            "format" => match value {
                "jpeg" | "jpg" => self.format = ExportFormat::Jpeg,
                "png" => self.format = ExportFormat::Png,
                _ => {}
            },
            "folder" => {
                if !value.is_empty() {
                    self.folder = Some(PathBuf::from(value));
                }
            }
            "rail" => {
                if let Some(rail) = parse_rail(value) {
                    self.rail = rail;
                }
            }
            "bind" => self.parse_bind(value),
            _ => {}
        }
    }

    fn parse_library_line(&mut self, key: &str, value: &str) -> bool {
        match key {
            "library_open" => {
                self.library_open = value != "0" && value != "false";
                true
            }
            "library_width" => {
                if let Some(width) = parse_clamped_f32(value, MIN_LIBRARY_WIDTH, MAX_LIBRARY_WIDTH)
                {
                    self.library_width = width;
                }
                true
            }
            "library_thumb_size" => {
                if let Some(size) =
                    parse_clamped_f32(value, MIN_LIBRARY_THUMB_SIZE, MAX_LIBRARY_THUMB_SIZE)
                {
                    self.library_thumb_size = size;
                }
                true
            }
            _ => false,
        }
    }

    fn parse_bind(&mut self, value: &str) {
        let Some((id, shortcut)) = value.split_once(' ') else {
            return;
        };
        let Some(command) = Command::from_id(id.trim()) else {
            return;
        };
        if !command.rebindable() {
            return;
        }
        if let Some(shortcut) = parse_shortcut(shortcut.trim()) {
            let _ = self.assign(command, shortcut);
        }
    }

    pub(super) fn encode(&self) -> String {
        let mut text = String::new();
        let _ = writeln!(text, "quality {}", self.quality);
        let format = match self.format {
            ExportFormat::Jpeg => "jpeg",
            ExportFormat::Png => "png",
        };
        let _ = writeln!(text, "format {format}");
        if let Some(folder) = &self.folder {
            let _ = writeln!(text, "folder {}", folder.display());
        }
        let _ = writeln!(text, "rail {:.6} {:.6}", self.rail[0], self.rail[1]);
        let _ = writeln!(text, "library_open {}", u8::from(self.library_open));
        let _ = writeln!(
            text,
            "library_width {:.1}",
            self.library_width
                .clamp(MIN_LIBRARY_WIDTH, MAX_LIBRARY_WIDTH)
        );
        let _ = writeln!(
            text,
            "library_thumb_size {:.1}",
            self.library_thumb_size
                .clamp(MIN_LIBRARY_THUMB_SIZE, MAX_LIBRARY_THUMB_SIZE)
        );
        for command in Command::ALL {
            if !command.rebindable() {
                continue;
            }
            let _ = writeln!(
                text,
                "bind {} {}",
                command.id(),
                encode_shortcut(self.binding(command))
            );
        }
        text
    }
}

fn parse_rail(value: &str) -> Option<[f32; 2]> {
    let mut parts = value.split_whitespace();
    let tool = parts.next()?.parse::<f32>().ok()?;
    let layers = parts.next()?.parse::<f32>().ok()?;
    (tool.is_finite() && layers.is_finite() && tool > 0.0 && layers > 0.0).then(|| {
        let sum = tool + layers;
        [tool / sum, layers / sum]
    })
}

fn parse_clamped_f32(value: &str, min: f32, max: f32) -> Option<f32> {
    value
        .parse::<f32>()
        .ok()
        .filter(|parsed| parsed.is_finite())
        .map(|parsed| parsed.clamp(min, max))
}
