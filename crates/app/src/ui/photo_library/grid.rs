use std::collections::HashSet;

use eframe::egui;

use crate::library::LibraryPhoto;
use crate::ui::draw::short_name;
use crate::ui::skeleton;
use crate::ui::{ACCENT, COVER_EMPTY, PudduScrollApp, TEXT};

struct GridPointer {
    primary_pressed: bool,
    press_pos: Option<egui::Pos2>,
    press_origin: Option<egui::Pos2>,
    latest_pos: Option<egui::Pos2>,
    mods: egui::Modifiers,
}

impl PudduScrollApp {
    pub(super) fn paint_library_grid(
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
        skeleton::paint(ui.ctx(), painter, thumb_rect, 6.0, COVER_EMPTY);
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
