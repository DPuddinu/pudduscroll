mod drag;
mod grid;

use std::collections::HashSet;
use std::sync::atomic::Ordering;

use eframe::egui;

use crate::library::LibraryPhoto;
use crate::settings::{MAX_LIBRARY_THUMB_SIZE, MIN_LIBRARY_THUMB_SIZE};
pub(super) use crate::ui::photo_library_import::LibraryImportState;
use crate::ui::{ACCENT, Confirm, HAIRLINE, INK, MUTED, PANEL, PudduScrollApp, Route};

impl PudduScrollApp {
    pub(super) fn paint_photo_library(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        let Route::Carousel(carousel_id) = self.route else {
            return;
        };
        ui.painter().rect_filled(rect, 0.0, PANEL);
        ui.painter().line_segment(
            [rect.right_top(), rect.right_bottom()],
            egui::Stroke::new(1.0, HAIRLINE),
        );

        let inner = rect.shrink2(egui::vec2(10.0, 10.0));
        let mut panel_ui = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("photo-library-panel")
                .max_rect(inner)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        panel_ui.set_clip_rect(rect);

        self.paint_library_header(&mut panel_ui);
        self.paint_library_progress(&mut panel_ui, inner.width());
        self.paint_library_size_slider(&mut panel_ui);

        let (items, used_sources) = self.library_snapshot(carousel_id);
        if items.is_empty() && self.library_import.is_none() {
            panel_ui.label(egui::RichText::new("No photos imported yet.").color(MUTED));
        }

        let scroll_res = self.paint_library_grid(&mut panel_ui, carousel_id, &items, &used_sources);
        let latest = ui
            .input(|input| input.pointer.latest_pos())
            .unwrap_or(egui::Pos2::ZERO);
        if scroll_res.inner_rect.contains(latest) && ui.input(|input| input.pointer.any_pressed()) {
            self.library_panel_focus = true;
        }
    }

    fn library_snapshot(&self, carousel_id: u64) -> (Vec<LibraryPhoto>, HashSet<String>) {
        self.library
            .carousels
            .iter()
            .find(|carousel| carousel.id == carousel_id)
            .map(|carousel| {
                let items = carousel.library_photos.clone();
                let used = used_library_sources(carousel);
                (items, used)
            })
            .unwrap_or_default()
    }

    fn paint_library_header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading("Library");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                #[cfg(not(target_arch = "wasm32"))]
                {
                    let importing = self.library_import.is_some();
                    ui.add_enabled_ui(!importing, |ui| {
                        egui::menu::MenuButton::from_button(
                            egui::Button::new(egui::RichText::new("Import").color(INK))
                                .fill(ACCENT),
                        )
                        .ui(ui, |ui| {
                            if ui.button("Import files…").clicked() {
                                ui.close();
                                self.start_library_import_files(ui.ctx());
                            }
                            if ui.button("Import folder…").clicked() {
                                ui.close();
                                self.start_library_import_folder(ui.ctx());
                            }
                        });
                    });
                }
                #[cfg(target_arch = "wasm32")]
                {
                    let import_btn = ui.add_enabled(
                        self.library_import.is_none(),
                        egui::Button::new(egui::RichText::new("Import").color(INK)).fill(ACCENT),
                    );
                    if import_btn.clicked() {
                        self.start_library_import_files(ui.ctx());
                    }
                }
            });
        });
    }

    fn paint_library_progress(&mut self, ui: &mut egui::Ui, inner_w: f32) {
        let Some(import) = self.library_import.as_ref() else {
            return;
        };
        ui.add_space(6.0);
        let frac = if import.total > 0 {
            (import.done as f32 / import.total as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let label = if import.total > 0 {
            format!("Importing {}/{}", import.done, import.total)
        } else {
            "Scanning…".to_string()
        };
        ui.horizontal(|ui| {
            ui.add(
                egui::ProgressBar::new(frac)
                    .text(label)
                    .desired_width((inner_w - 68.0).max(60.0)),
            );
            if ui.button("Cancel").clicked() {
                import.cancel.store(true, Ordering::Relaxed);
            }
        });
    }

    fn paint_library_size_slider(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Size").color(MUTED));
            let slider = ui.add(
                egui::Slider::new(
                    &mut self.settings.library_thumb_size,
                    MIN_LIBRARY_THUMB_SIZE..=MAX_LIBRARY_THUMB_SIZE,
                )
                .show_value(false),
            );
            if slider.drag_stopped() || (slider.changed() && !ui.input(|i| i.pointer.any_down())) {
                let _ = self.settings.save();
            }
        });
        ui.add_space(6.0);
    }

    pub(super) fn clear_library_selection(&mut self) {
        self.library_panel_focus = false;
        self.library_selected.clear();
        self.library_anchor = None;
        self.library_marquee = None;
    }

    pub(super) fn prompt_delete_library_photos(&mut self) {
        if self.library_selected.is_empty() {
            return;
        }
        let mut ids: Vec<u64> = self.library_selected.iter().copied().collect();
        ids.sort_unstable();
        self.confirm = Some(Confirm::DeleteLibraryPhotos(ids));
    }
}

fn used_library_sources(carousel: &crate::library::Carousel) -> HashSet<String> {
    carousel
        .layout
        .frames
        .iter()
        .filter(|frame| frame.photo.is_some())
        .filter_map(|frame| carousel.photos.get(&frame.id))
        .filter_map(|blob| blob.source.as_deref().filter(|src| !src.is_empty()))
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::io::Cursor;

    use image::{ImageFormat, RgbaImage};
    use pudduscroll_core::{AspectRatio, Layout};

    use super::used_library_sources;
    use crate::library::{Blob, Carousel, blob_from_bytes};

    fn test_blob(name: &str, source: Option<&str>) -> Blob {
        let mut bytes = Vec::new();
        RgbaImage::new(1, 1)
            .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
            .unwrap();
        let mut blob = blob_from_bytes(name, bytes).unwrap();
        blob.source = source.map(str::to_owned);
        blob
    }

    fn test_carousel() -> Carousel {
        let mut layout = Layout::new(AspectRatio::FOUR_FIVE);
        layout.add_canvas();
        Carousel {
            id: 1,
            name: "test".to_string(),
            layout,
            photos: HashMap::new(),
            disk: HashMap::new(),
            cover: None,
            grid_cells: 4,
            snapshots: Vec::new(),
            library_photos: Vec::new(),
            next_photo_id: 1,
        }
    }

    #[test]
    fn used_sources_only_counts_live_frame_photos() {
        let mut carousel = test_carousel();
        let placed = carousel.layout.add_frame(0);
        carousel.layout.fill_frame(placed, "placed.png", 1, 1);
        carousel
            .photos
            .insert(placed, test_blob("placed.png", Some("/a/placed.png")));

        let empty_frame = carousel.layout.add_frame(0);
        carousel
            .photos
            .insert(empty_frame, test_blob("empty.png", Some("/a/empty.png")));

        let orphan = pudduscroll_core::FrameId(999);
        carousel
            .photos
            .insert(orphan, test_blob("orphan.png", Some("/a/orphan.png")));

        let blank = carousel.layout.add_frame(1);
        carousel.layout.fill_frame(blank, "blank.png", 1, 1);
        carousel
            .photos
            .insert(blank, test_blob("blank.png", Some("")));

        let used = used_library_sources(&carousel);
        assert!(used.contains("/a/placed.png"));
        assert!(!used.contains("/a/empty.png"));
        assert!(!used.contains("/a/orphan.png"));
        assert!(!used.contains(""));
    }
}
