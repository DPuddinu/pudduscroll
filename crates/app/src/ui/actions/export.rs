use std::path::{Path, PathBuf};
use std::sync::mpsc;

#[cfg(not(target_arch = "wasm32"))]
use pudduscroll_core::existing_export_files;
use pudduscroll_core::{
    EncodedCanvas, ExportError, ExportFormat, ExportSettings, canvas_file_name,
    export_layout_canvases_streaming, layout_export_width, write_canvases,
};

use crate::ui::{ExportUpdate, PudduScrollApp};

#[cfg(target_arch = "wasm32")]
use super::zip_file_name;

impl PudduScrollApp {
    #[cfg(target_arch = "wasm32")]
    pub(in crate::ui) fn start_export(&mut self) {
        self.launch_download();
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(in crate::ui) fn choose_export_folder(&mut self) {
        let Some(dir) = self.pick_export_folder() else {
            return;
        };
        if self.settings.folder.as_ref() != Some(&dir) {
            self.settings.folder = Some(dir);
            self.save_settings();
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(in crate::ui) fn export_saved_folder(&mut self) -> bool {
        match self.settings.folder.clone() {
            Some(dir) if dir.is_dir() => {
                self.export_into(dir);
                true
            }
            _ => {
                self.settings.folder = None;
                self.save_settings();
                self.toast("Choose a folder");
                false
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn pick_export_folder(&self) -> Option<PathBuf> {
        let mut dialog = rfd::FileDialog::new();
        if let Some(dir) = &self.settings.folder
            && dir.is_dir()
        {
            dialog = dialog.set_directory(dir);
        }
        dialog.pick_folder()
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn export_into(&mut self, dir: PathBuf) {
        let name = self.item_name();
        let Some(count) = self.layout().map(|layout| layout.canvas_count) else {
            return;
        };
        let existing = existing_export_files(&dir, &name, self.settings.format, count);
        if !existing.is_empty() {
            self.overwrite_names = existing;
            self.overwrite_dir = Some(dir);
            return;
        }
        self.launch_export(dir);
    }

    pub(in crate::ui) fn confirm_overwrite(&mut self) {
        let Some(dir) = self.overwrite_dir.take() else {
            return;
        };
        self.overwrite_names.clear();
        self.launch_export(dir);
    }

    pub(in crate::ui) fn cancel_overwrite(&mut self) {
        self.overwrite_dir = None;
        self.overwrite_names.clear();
    }

    fn launch_export(&mut self, dir: PathBuf) {
        let name = self.item_name();
        self.launch_job(move |encoded, format| save_folder(&dir, &name, encoded, format));
    }

    #[cfg(target_arch = "wasm32")]
    fn launch_download(&mut self) {
        let name = self.item_name();
        let file_name = zip_file_name(&name);
        self.launch_job(move |encoded, format| {
            let bytes = zip_slides(&name, encoded, format)?;
            crate::host::download(&file_name, &bytes)?;
            Ok(format!("Downloaded {file_name}"))
        });
    }

    fn launch_job(
        &mut self,
        finish: impl FnOnce(&[EncodedCanvas], ExportFormat) -> Result<String, String> + Send + 'static,
    ) {
        let Some(layout) = self.layout().cloned() else {
            return;
        };
        let quality = self.settings.quality;
        let format = self.settings.format;
        let (tx, rx) = mpsc::channel();
        self.exporting = true;
        self.export_done = 0;
        self.status = "Exporting…".to_string();
        self.export_rx = Some(rx);
        let estimated = self
            .estimate_canvases
            .take()
            .filter(|_| self.estimate_for == Some((self.geometry_revision, quality, format)));
        if let Some(canvases) = estimated {
            crate::host::spawn(move || {
                let _ = tx.send(ExportUpdate::Saving);
                let _ = tx.send(ExportUpdate::Finished(finish(&canvases, format)));
            });
            return;
        }
        let encoded = self.original_sources();
        let progress = tx.clone();
        crate::host::spawn(move || {
            let outcome = (|| {
                let _ = progress.send(ExportUpdate::Exporting {
                    done: 0,
                    total: layout.canvas_count,
                });
                let encoded = export_layout_canvases_streaming(
                    &layout,
                    ExportSettings {
                        width: layout_export_width(&layout),
                        quality,
                        format,
                    },
                    |frame_id| match encoded.get(&frame_id) {
                        Some(source) => source.load().map(Some).map_err(ExportError::Encode),
                        None => Ok(None),
                    },
                    &|done, total| {
                        let _ = progress.send(ExportUpdate::Exporting { done, total });
                    },
                )
                .map_err(|error| error.to_string())?;
                let _ = progress.send(ExportUpdate::Saving);
                finish(&encoded, format)
            })();
            let _ = tx.send(ExportUpdate::Finished(outcome));
        });
    }
}

fn save_folder(
    dir: &Path,
    name: &str,
    encoded: &[EncodedCanvas],
    format: ExportFormat,
) -> Result<String, String> {
    let count = encoded.len();
    write_canvases(dir, name, format, encoded).map_err(|error: ExportError| error.to_string())?;
    let sample = canvas_file_name(name, 0, format);
    Ok(format!(
        "Exported {count} images to {} ({sample})",
        dir.display()
    ))
}

#[cfg(target_arch = "wasm32")]
fn zip_slides(
    name: &str,
    canvases: &[EncodedCanvas],
    format: ExportFormat,
) -> Result<Vec<u8>, String> {
    use std::io::{Cursor, Write};

    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for (index, canvas) in canvases.iter().enumerate() {
        writer
            .start_file(canvas_file_name(name, index, format), options)
            .map_err(|error| format!("Could not pack the export: {error}"))?;
        writer
            .write_all(&canvas.bytes)
            .map_err(|error| format!("Could not pack the export: {error}"))?;
    }
    writer
        .finish()
        .map_err(|error| format!("Could not pack the export: {error}"))
        .map(Cursor::into_inner)
}
