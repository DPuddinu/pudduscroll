use eframe::egui;

use crate::ui::draw::dialog_frame;
use crate::ui::{ACCENT, INK, TEXT};

pub(super) const TOAST_MARGIN: f32 = 24.0;
pub(super) const TOAST_BOTTOM: f32 = 32.0;
const TOAST_W: f32 = 360.0;

pub(super) struct ToastOutcome {
    pub(super) height: f32,
    pub(super) hover: bool,
    pub(super) dismiss: bool,
    pub(super) undo: bool,
}

pub(super) fn show_toast_area(
    ctx: &egui::Context,
    toast_id: u64,
    text: &str,
    undoable: bool,
    shown: f32,
    inset_x: f32,
    offset_y: f32,
) -> ToastOutcome {
    let mut hover = false;
    let mut dismiss = false;
    let mut undo = false;
    let area = egui::Area::new(egui::Id::unique(("toast", toast_id)))
        .order(egui::Order::Debug)
        .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-inset_x, -offset_y))
        .default_width(TOAST_W)
        .default_height(1.0)
        .fade_in(false)
        .movable(false)
        .sense(egui::Sense::hover())
        .show(ctx, |ui| {
            ui.set_opacity(shown);
            ui.set_max_width(TOAST_W);
            let layer_id = ui.layer_id();
            let start = ui.ctx().graphics(|gfx| {
                gfx.get(layer_id)
                    .map_or(egui::layers::ShapeIdx(0), egui::layers::PaintList::next_idx)
            });
            let mut acted = false;
            let inner = toast_frame().show(ui, |ui| {
                acted = toast_body(ui, text, undoable);
            });
            let transform = toast_transform(inner.response.rect.right_bottom(), shown);
            if transform != egui::emath::TSTransform::IDENTITY {
                ui.ctx().graphics_mut(|gfx| {
                    let layer = gfx.entry(layer_id);
                    let end = layer.next_idx();
                    layer.transform_after_rounding_range(start, end, transform);
                });
            }
            let (hovered, clicked) = if undoable {
                (
                    inner.response.container_hovered(),
                    inner.response.container_clicked() || acted,
                )
            } else {
                let response = inner.response.interact(egui::Sense::click());
                (response.hovered(), response.clicked())
            };
            if hovered {
                hover = true;
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            dismiss = clicked;
            undo = undoable && acted;
            inner.response.rect
        });
    ToastOutcome {
        height: area.inner.height(),
        hover: hover || area.response.hovered(),
        dismiss,
        undo,
    }
}

fn toast_body(ui: &mut egui::Ui, text: &str, undoable: bool) -> bool {
    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
    if !undoable {
        ui.label(egui::RichText::new(text).color(TEXT).size(14.0));
        return false;
    }
    let mut acted = false;
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let undo = ui
                .add(
                    egui::Button::new(egui::RichText::new("Undo").color(INK).size(14.0))
                        .fill(ACCENT),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if undo.clicked() {
                acted = true;
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                ui.label(egui::RichText::new(text).color(TEXT).size(14.0));
            });
        });
    });
    acted
}

pub(super) fn toast_shadow() -> egui::Shadow {
    egui::Shadow {
        offset: [0, 4],
        blur: 16,
        spread: 0,
        color: egui::Color32::from_black_alpha(96),
    }
}

pub(super) fn toast_inset() -> egui::Vec2 {
    let edge = toast_shadow().margin();
    egui::vec2(TOAST_MARGIN + edge.right, TOAST_BOTTOM + edge.bottom)
}

pub(super) fn toast_transform(pivot: egui::Pos2, shown: f32) -> egui::emath::TSTransform {
    let scale = 1.0 - 0.06 * (1.0 - shown);
    egui::emath::TSTransform::new((1.0 - scale) * pivot.to_vec2(), scale)
}

fn toast_frame() -> egui::Frame {
    dialog_frame().shadow(toast_shadow())
}
