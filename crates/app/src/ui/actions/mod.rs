mod export;
mod paste;
mod photos;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;

use pudduscroll_core::{
    ExportError, ExportSettings, FrameId, export_layout_canvases_streaming, layout_export_width,
};
use web_time::Instant;

use crate::library::BlobBytes;
use crate::ui::{EstimateMsg, EstimateUpdate, PudduScrollApp, Route};

impl PudduScrollApp {
    pub(in crate::ui) fn schedule_estimate(&mut self) {
        self.estimate_after = Some(Instant::now() + Duration::from_millis(280));
        self.estimate_label.clear();
        self.estimate_done = 0;
    }

    pub(in crate::ui) fn open_export(&mut self) {
        self.preview_index = 0;
        self.export_open = true;
        self.schedule_estimate();
    }

    pub(in crate::ui) fn close_export_modal(&mut self) {
        self.export_open = false;
        self.estimate_canvases = None;
        self.estimate_rx = None;
        self.estimate_after = None;
        self.estimate_label.clear();
    }

    pub(super) fn original_sources(&self) -> HashMap<FrameId, SourceBytes> {
        let Route::Carousel(id) = self.route else {
            return HashMap::new();
        };
        let Some(carousel) = self
            .library
            .carousels
            .iter()
            .find(|carousel| carousel.id == id)
        else {
            return HashMap::new();
        };
        carousel
            .photos
            .iter()
            .map(|(frame_id, blob)| {
                let source = match &blob.bytes {
                    BlobBytes::InMemory(bytes) => SourceBytes::Memory(Arc::clone(bytes)),
                    BlobBytes::OnDisk(path) => SourceBytes::Disk(path.clone()),
                };
                (*frame_id, source)
            })
            .collect()
    }

    pub(in crate::ui) fn spawn_estimate(&mut self) {
        self.estimate_after = None;
        self.estimate_done = 0;
        self.estimate_label.clear();
        let Some(layout) = self.layout().cloned() else {
            return;
        };
        let encoded = self.original_sources();
        let quality = self.settings.quality;
        let format = self.settings.format;
        let geometry = self.geometry_revision;
        let (tx, rx) = mpsc::channel();
        let progress = tx.clone();
        crate::host::spawn(move || {
            let _ = progress.send(EstimateUpdate::Slide {
                done: 0,
                total: layout.canvas_count,
            });
            let result = export_layout_canvases_streaming(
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
                    let _ = progress.send(EstimateUpdate::Slide { done, total });
                },
            )
            .map(Arc::from)
            .map_err(|error| error.to_string());
            let _ = tx.send(EstimateUpdate::Ready(EstimateMsg {
                geometry,
                quality,
                format,
                result,
            }));
        });
        self.estimate_rx = Some(rx);
    }
}

pub(super) enum SourceBytes {
    Memory(Arc<[u8]>),
    Disk(PathBuf),
}

impl SourceBytes {
    pub(super) fn load(&self) -> Result<Arc<[u8]>, String> {
        match self {
            SourceBytes::Memory(bytes) => Ok(Arc::clone(bytes)),
            SourceBytes::Disk(path) => crate::disk::read(path)
                .map(Arc::from)
                .map_err(|error| format!("Could not read {}: {error}", path.display())),
        }
    }
}

pub(super) fn zip_file_name(name: &str) -> String {
    let mut file = String::new();
    for ch in name.chars() {
        if matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || ch.is_control() {
            file.push('-');
        } else {
            file.push(ch);
        }
    }
    let file = file.trim().trim_end_matches(['.', ' ']);
    if file.is_empty() {
        "carousel.zip".to_string()
    } else {
        format!("{file}.zip")
    }
}
