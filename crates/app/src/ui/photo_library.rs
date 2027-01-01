use std::collections::HashSet;
use std::sync::atomic::Ordering;

use eframe::egui;

use super::draw::{screen_to_norm, short_name};
use super::strip_paint::canvas_screen;
use super::{
    ACCENT, BG, COVER_EMPTY, Confirm, DecodeTarget, HAIRLINE, INK, IncomingPhoto, MUTED, PANEL,
    PudduScrollApp, Route, TEXT,
};
use crate::library::LibraryPhoto;
use crate::settings::{MAX_LIBRARY_THUMB_SIZE, MIN_LIBRARY_THUMB_SIZE};

pub(super) use super::photo_library_import::LibraryImportState;

struct GridPointer {
    primary_pressed: bool,
    press_pos: Option<egui::Pos2>,
    press_origin: Option<egui::Pos2>,
    latest_pos: Option<egui::Pos2>,
    mods: egui::Modifiers,
}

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

    fn paint_library_grid(
        &mut self,
        panel_ui: &mut egui::Ui,
        carousel_id: u64,
        items: &[LibraryPhoto],
        used_sources: &HashSet<String>,
    ) -> egui::scroll_area::ScrollAreaOutput<()> {
        let gap = 8.0;
        let label_h = 18.0;
        egui::ScrollArea::vertical()
            .id_salt("photo-library-grid")
            .auto_shrink([false, false])
            .show(panel_ui, |ui| {
                let avail_w = ui.available_width().max(60.0);
                let cols = ((avail_w + gap) / (self.settings.library_thumb_size + gap))
                    .floor()
                    .max(1.0) as usize;
                let tile_w = ((avail_w - gap * (cols.saturating_sub(1) as f32)) / cols as f32)
                    .floor()
                    .max(48.0);
                let tile_h = tile_w + label_h;
                let rows = items.len().div_ceil(cols).max(1);
                let total_h = (rows as f32 * (tile_h + gap)).max(ui.available_height());
                let (grid_rect, grid_response) = ui.allocate_exact_size(
                    egui::vec2(avail_w, total_h),
                    egui::Sense::click_and_drag(),
                );
                let pointer = read_grid_pointer(ui);
                let mut hit_tile = false;
                let mut tile_rects = Vec::with_capacity(items.len());
                for (idx, item) in items.iter().enumerate() {
                    let col = idx % cols;
                    let row = idx / cols;
                    let min = egui::pos2(
                        grid_rect.left() + col as f32 * (tile_w + gap),
                        grid_rect.top() + row as f32 * (tile_h + gap),
                    );
                    let tile = egui::Rect::from_min_size(min, egui::vec2(tile_w, tile_h));
                    tile_rects.push((item.id, tile));
                    if self.paint_library_tile(
                        ui,
                        carousel_id,
                        items,
                        idx,
                        item,
                        tile,
                        tile_w,
                        used_sources,
                        &pointer,
                    ) {
                        hit_tile = true;
                    }
                }
                self.update_grid_marquee(
                    ui,
                    grid_rect,
                    &grid_response,
                    &pointer,
                    hit_tile,
                    &tile_rects,
                );
            })
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "tile layout, selection, and pointer state are computed per grid cell"
    )]
    fn paint_library_tile(
        &mut self,
        ui: &mut egui::Ui,
        carousel_id: u64,
        items: &[LibraryPhoto],
        idx: usize,
        item: &LibraryPhoto,
        tile: egui::Rect,
        tile_w: f32,
        used_sources: &HashSet<String>,
        pointer: &GridPointer,
    ) -> bool {
        let thumb_rect = egui::Rect::from_min_size(tile.min, egui::vec2(tile_w, tile_w));
        let tile_res = ui
            .interact(
                tile,
                egui::Id::unique(("lib-tile", carousel_id, item.id)),
                egui::Sense::click_and_drag(),
            )
            .on_hover_text(&item.name);
        let hit =
            pointer.primary_pressed && pointer.press_pos.is_some_and(|pos| tile.contains(pos));
        if hit {
            self.select_library_tile(items, idx, item.id, pointer.mods);
        }
        if tile_res.dragged()
            && self.library_drag_photo.is_none()
            && let Some(origin) = pointer.press_origin
            && let Some(pos) = pointer.latest_pos
            && pos.distance(origin) > 6.0
        {
            self.library_panel_focus = true;
            self.library_drag_photo = Some((item.id, pos));
        }

        let visible = ui.is_rect_visible(tile);
        let tex_id = visible
            .then(|| self.request_library_texture(ui.ctx(), carousel_id, item))
            .flatten();
        if !visible {
            return hit;
        }
        let selected = self.library_selected.contains(&item.id);
        let is_used = item
            .source
            .as_ref()
            .is_some_and(|src| used_sources.contains(src));
        draw_library_tile(ui, tile, thumb_rect, item, tex_id, selected, is_used);
        hit
    }

    fn select_library_tile(
        &mut self,
        items: &[LibraryPhoto],
        idx: usize,
        item_id: u64,
        mods: egui::Modifiers,
    ) {
        self.library_panel_focus = true;
        if mods.command || mods.ctrl {
            if !self.library_selected.remove(&item_id) {
                self.library_selected.insert(item_id);
            }
            self.library_anchor = Some(item_id);
        } else if mods.shift
            && let Some(anchor) = self.library_anchor
            && let Some(a_idx) = items.iter().position(|it| it.id == anchor)
        {
            let (lo, hi) = if a_idx <= idx {
                (a_idx, idx)
            } else {
                (idx, a_idx)
            };
            self.library_selected.clear();
            for it in &items[lo..=hi] {
                self.library_selected.insert(it.id);
            }
        } else {
            self.library_selected.clear();
            self.library_selected.insert(item_id);
            self.library_anchor = Some(item_id);
        }
    }

    fn update_grid_marquee(
        &mut self,
        ui: &mut egui::Ui,
        grid_rect: egui::Rect,
        grid_response: &egui::Response,
        pointer: &GridPointer,
        hit_tile: bool,
        tile_rects: &[(u64, egui::Rect)],
    ) {
        if pointer.primary_pressed
            && !hit_tile
            && pointer.press_pos.is_some_and(|pos| grid_rect.contains(pos))
            && !(pointer.mods.command || pointer.mods.ctrl || pointer.mods.shift)
        {
            self.library_panel_focus = true;
            self.library_selected.clear();
        }
        if grid_response.drag_started() {
            self.library_panel_focus = true;
            if let Some(origin) = pointer.press_origin {
                self.library_marquee = Some((origin, origin));
            }
        }
        let Some((start, end)) = self.library_marquee.as_mut() else {
            return;
        };
        if let Some(pos) = ui.input(|input| input.pointer.latest_pos()) {
            *end = pos;
        }
        let marquee = egui::Rect::from_two_pos(*start, *end);
        paint_marquee(ui.painter(), marquee);
        self.library_selected.clear();
        for (id, tile) in tile_rects {
            if marquee.intersects(*tile) {
                self.library_selected.insert(*id);
            }
        }
        if ui.input(|input| input.pointer.any_released()) {
            self.library_marquee = None;
        }
    }

    pub(super) fn paint_library_drag_overlay(
        &mut self,
        ctx: &egui::Context,
        editor_rect: egui::Rect,
    ) {
        let Some((photo_id, mut pos)) = self.library_drag_photo else {
            return;
        };
        let Route::Carousel(carousel_id) = self.route else {
            self.library_drag_photo = None;
            return;
        };
        if let Some(latest) = ctx.input(|input| input.pointer.latest_pos()) {
            pos = latest;
            self.library_drag_photo = Some((photo_id, pos));
        }
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            egui::Id::unique("library-drag-overlay"),
        ));
        self.paint_drag_target(&painter, editor_rect, pos);
        if let Some(tex) = self.library_textures.get(&(carousel_id, photo_id)) {
            paint_drag_preview(&painter, pos, tex.id());
        }
        if ctx.input(|input| input.pointer.any_released()) {
            self.library_drag_photo = None;
            if editor_rect.contains(pos) {
                self.drop_library_photo(ctx, carousel_id, photo_id, pos);
            }
        }
    }

    fn paint_drag_target(&self, painter: &egui::Painter, editor_rect: egui::Rect, pos: egui::Pos2) {
        if !editor_rect.contains(pos) {
            return;
        }
        let Some(strip) = self.strip_rect else {
            return;
        };
        let Some((_, count)) = self.metrics() else {
            return;
        };
        let (nx, ny) = screen_to_norm(strip, count, pos);
        let target_rect = if let Some(frame_id) =
            self.layout().and_then(|layout| layout.frame_at(nx, ny))
            && let Some(frame) = self.layout().and_then(|layout| layout.frame(frame_id))
        {
            super::draw::frame_screen(strip, count, frame)
        } else if let Some(canvas_idx) = pudduscroll_core::canvas_at(count, nx, ny) {
            canvas_screen(strip, count, canvas_idx)
        } else {
            let canvas_w = strip.width() / count.max(1) as f32;
            egui::Rect::from_center_size(pos, egui::vec2(canvas_w, strip.height()))
        };
        painter.rect_stroke(
            target_rect,
            0.0,
            egui::Stroke::new(2.0, ACCENT),
            egui::StrokeKind::Inside,
        );
    }

    fn drop_library_photo(
        &mut self,
        ctx: &egui::Context,
        carousel_id: u64,
        photo_id: u64,
        pos: egui::Pos2,
    ) {
        let Some(photo) = self
            .library
            .carousels
            .iter()
            .find(|carousel| carousel.id == carousel_id)
            .and_then(|carousel| {
                carousel
                    .library_photos
                    .iter()
                    .find(|item| item.id == photo_id)
            })
            .cloned()
        else {
            return;
        };
        let Some(strip) = self.strip_rect else {
            return;
        };
        let Some((_, count)) = self.metrics() else {
            return;
        };
        let (nx, ny) = screen_to_norm(strip, count, pos);

        let mut placed_outside = false;
        let target_frame =
            if let Some(frame_id) = self.layout().and_then(|layout| layout.frame_at(nx, ny)) {
                self.checkpoint();
                Some(frame_id)
            } else if let Some(canvas_idx) = pudduscroll_core::canvas_at(count, nx, ny) {
                self.checkpoint();
                let id = self.layout_mut().map(|layout| {
                    let id = layout.add_frame(canvas_idx);
                    layout.set_frame_rect(id, canvas_idx as f32, 0.0, 1.0, 1.0);
                    id
                });
                self.active_canvas = Some(canvas_idx);
                id
            } else {
                placed_outside = true;
                let nearest = if count == 0 {
                    0
                } else {
                    (nx.floor() as isize).clamp(0, count as isize - 1) as usize
                };
                self.checkpoint();
                let id = self.layout_mut().map(|layout| {
                    let id = layout.add_frame(nearest);
                    layout.set_frame_rect(id, nx - 0.5, ny - 0.5, 1.0, 1.0);
                    id
                });
                self.active_canvas = Some(nearest);
                id
            };

        let Some(frame_id) = target_frame else {
            return;
        };
        if self.loading.contains_key(&(carousel_id, frame_id)) {
            return;
        }
        let token = self.next_token();
        self.loading.insert((carousel_id, frame_id), token);
        if placed_outside {
            self.edit_frame = true;
        }
        self.library_panel_focus = false;
        self.status = format!("Loading {}…", photo.name);
        ctx.request_repaint();
        let tx = self.photo_tx.clone();
        crate::host::spawn(move || {
            let result = crate::library::load_library_photo(carousel_id, &photo);
            let _ = tx.send(IncomingPhoto::Decoded {
                token,
                target: DecodeTarget::TrayPhoto {
                    carousel_id,
                    frame_id,
                },
                result,
            });
        });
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

fn read_grid_pointer(ui: &egui::Ui) -> GridPointer {
    ui.input(|input| GridPointer {
        primary_pressed: input.pointer.primary_pressed(),
        press_pos: input
            .pointer
            .interact_pos()
            .or_else(|| input.pointer.latest_pos()),
        press_origin: input.pointer.press_origin(),
        latest_pos: input.pointer.latest_pos(),
        mods: input.modifiers,
    })
}

fn draw_library_tile(
    ui: &egui::Ui,
    tile: egui::Rect,
    thumb_rect: egui::Rect,
    item: &LibraryPhoto,
    tex_id: Option<egui::TextureId>,
    selected: bool,
    is_used: bool,
) {
    let painter = ui.painter();
    if let Some(tex_id) = tex_id {
        painter.rect_filled(thumb_rect, 6.0, COVER_EMPTY);
        let (w, h) = (item.width as f32, item.height as f32);
        let aspect = (w / h.max(1.0)).max(0.01);
        let fit = if aspect > 1.0 {
            let iw = thumb_rect.width();
            let ih = iw / aspect;
            egui::Rect::from_center_size(thumb_rect.center(), egui::vec2(iw, ih))
        } else {
            let ih = thumb_rect.height();
            let iw = ih * aspect;
            egui::Rect::from_center_size(thumb_rect.center(), egui::vec2(iw, ih))
        };
        painter.image(
            tex_id,
            fit,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );
    } else {
        super::skeleton::paint(ui.ctx(), painter, thumb_rect, 6.0, COVER_EMPTY);
    }
    if selected {
        painter.rect_stroke(
            thumb_rect.shrink(1.0),
            6.0,
            egui::Stroke::new(2.0, ACCENT),
            egui::StrokeKind::Inside,
        );
    }
    if is_used {
        let badge = egui::pos2(thumb_rect.right() - 8.0, thumb_rect.top() + 8.0);
        painter.circle_filled(badge, 4.0, ACCENT);
    }
    let name_rect = egui::Rect::from_min_max(
        egui::pos2(tile.left() + 2.0, thumb_rect.bottom() + 2.0),
        egui::pos2(tile.right() - 2.0, tile.bottom()),
    );
    let galley = painter.layout_no_wrap(
        short_name(&item.name),
        egui::FontId::proportional(13.0),
        if selected { ACCENT } else { TEXT },
    );
    painter
        .with_clip_rect(name_rect)
        .galley(name_rect.left_top(), galley, egui::Color32::WHITE);
}

fn paint_marquee(painter: &egui::Painter, marquee: egui::Rect) {
    painter.rect_filled(
        marquee,
        2.0,
        egui::Color32::from_rgba_unmultiplied(ACCENT.r(), ACCENT.g(), ACCENT.b(), 36),
    );
    painter.rect_stroke(
        marquee,
        2.0,
        egui::Stroke::new(1.0, ACCENT),
        egui::StrokeKind::Inside,
    );
}

fn paint_drag_preview(painter: &egui::Painter, pos: egui::Pos2, tex_id: egui::TextureId) {
    let preview =
        egui::Rect::from_center_size(pos + egui::vec2(18.0, 18.0), egui::vec2(56.0, 56.0));
    painter.rect_filled(preview, 6.0, BG);
    painter.image(
        tex_id,
        preview.shrink(2.0),
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        egui::Color32::from_white_alpha(220),
    );
    painter.rect_stroke(
        preview,
        6.0,
        egui::Stroke::new(1.5, ACCENT),
        egui::StrokeKind::Inside,
    );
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
