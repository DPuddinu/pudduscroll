use eframe::egui;

#[cfg(windows)]
use super::MENU_PAD_X;
#[cfg(windows)]
use crate::ui::{BG, HAIRLINE, MENU_H, SELECT_BG, TEXT};

#[cfg(windows)]
const CAPTION_BUTTON_W: f32 = 46.0;
#[cfg(windows)]
const CAPTION_ICON: f32 = 16.0;

pub(super) fn caption_lead() -> f32 {
    #[cfg(windows)]
    {
        MENU_PAD_X + CAPTION_ICON + MENU_PAD_X
    }
    #[cfg(not(windows))]
    {
        0.0
    }
}

pub(super) fn caption_reserve() -> f32 {
    #[cfg(windows)]
    {
        CAPTION_BUTTON_W * 3.0
    }
    #[cfg(not(windows))]
    {
        0.0
    }
}

#[cfg(windows)]
pub(super) fn round_window(frame: &eframe::Frame) {
    use std::sync::atomic::{AtomicBool, Ordering};
    use winit::platform::windows::{CornerPreference, WindowExtWindows};

    static DONE: AtomicBool = AtomicBool::new(false);
    if DONE.load(Ordering::Relaxed) {
        return;
    }
    if let Some(window) = frame.winit_window() {
        window.set_corner_preference(CornerPreference::Round);
        DONE.store(true, Ordering::Relaxed);
    }
}

#[cfg(windows)]
fn caption_icon(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let id = egui::Id::unique("caption-icon");
    if let Some(handle) = ctx.data(|data| data.get_temp::<egui::TextureHandle>(id)) {
        return Some(handle);
    }
    let decoded = image::load_from_memory(include_bytes!("../../../assets/icon.png"))
        .ok()?
        .to_rgba8();
    let handle = crate::ui::draw::texture_from_preview(ctx, "caption-icon", &decoded);
    ctx.data_mut(|data| data.insert_temp(id, handle.clone()));
    Some(handle)
}

#[cfg(windows)]
pub(super) fn paint_caption_icon(ui: &mut egui::Ui, bar: egui::Rect) {
    let Some(texture) = caption_icon(ui.ctx()) else {
        return;
    };
    let rect = egui::Rect::from_center_size(
        egui::pos2(bar.left() + MENU_PAD_X + CAPTION_ICON * 0.5, bar.center().y),
        egui::vec2(CAPTION_ICON, CAPTION_ICON),
    );
    ui.painter().image(
        texture.id(),
        rect,
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        egui::Color32::WHITE,
    );
}

#[cfg(windows)]
pub(super) fn caption_drag(ui: &mut egui::Ui, bar: egui::Rect, salt: &str) {
    let response = ui.interact(bar, egui::Id::unique(salt), egui::Sense::click_and_drag());
    if response.double_clicked() {
        let maximized = ui.input(|input| input.viewport().maximized.unwrap_or(false));
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
    } else if response.drag_started_by(egui::PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
}

#[cfg(windows)]
#[derive(Clone, Copy)]
enum Caption {
    Minimize,
    Maximize,
    Restore,
    Close,
}

#[cfg(windows)]
pub(super) fn caption_buttons(ui: &mut egui::Ui, rect: egui::Rect) {
    let maximized = ui.input(|input| input.viewport().maximized.unwrap_or(false));
    let kinds = [
        ("caption-min", Caption::Minimize),
        (
            "caption-max",
            if maximized {
                Caption::Restore
            } else {
                Caption::Maximize
            },
        ),
        ("caption-close", Caption::Close),
    ];
    let width = rect.width() / 3.0;
    let mut x = rect.left();
    for (salt, kind) in kinds {
        let button =
            egui::Rect::from_min_size(egui::pos2(x, rect.top()), egui::vec2(width, rect.height()));
        x += width;
        let response = ui.interact(button, egui::Id::unique(salt), egui::Sense::click());
        let cover = if response.hovered() { SELECT_BG } else { BG };
        if response.hovered() {
            ui.painter().rect_filled(button, 0.0, cover);
        }
        paint_caption(ui.painter(), button, kind, cover);
        if response.clicked() {
            let command = match kind {
                Caption::Minimize => egui::ViewportCommand::Minimized(true),
                Caption::Maximize | Caption::Restore => {
                    egui::ViewportCommand::Maximized(!maximized)
                }
                Caption::Close => egui::ViewportCommand::Close,
            };
            ui.ctx().send_viewport_cmd(command);
        }
    }
}

#[cfg(windows)]
fn paint_caption(painter: &egui::Painter, rect: egui::Rect, kind: Caption, cover: egui::Color32) {
    let stroke = egui::Stroke::new(1.0, TEXT);
    let glyph = egui::Rect::from_center_size(rect.center(), egui::vec2(10.0, 10.0));
    match kind {
        Caption::Minimize => {
            let y = rect.center().y;
            painter.line_segment(
                [egui::pos2(glyph.left(), y), egui::pos2(glyph.right(), y)],
                stroke,
            );
        }
        Caption::Maximize => {
            painter.rect_stroke(glyph, 0.0, stroke, egui::StrokeKind::Inside);
        }
        Caption::Restore => {
            let back = glyph.translate(egui::vec2(2.0, -2.0));
            let front = glyph.translate(egui::vec2(-2.0, 2.0));
            painter.rect_stroke(back, 0.0, stroke, egui::StrokeKind::Inside);
            painter.rect_filled(front.shrink(0.5), 0.0, cover);
            painter.rect_stroke(front, 0.0, stroke, egui::StrokeKind::Inside);
        }
        Caption::Close => {
            painter.line_segment([glyph.left_top(), glyph.right_bottom()], stroke);
            painter.line_segment([glyph.right_top(), glyph.left_bottom()], stroke);
        }
    }
}

#[cfg(windows)]
pub(super) fn window_resize(ui: &mut egui::Ui, window: egui::Rect) {
    let maximized = ui.input(|input| input.viewport().maximized.unwrap_or(false));
    if maximized {
        return;
    }
    let band = 4.0;
    let corner = 8.0;
    let below = window.top() + MENU_H;
    resize_band(
        ui,
        egui::Rect::from_min_max(
            egui::pos2(window.left() + corner, window.top()),
            egui::pos2(window.right() - caption_reserve(), window.top() + band),
        ),
        "edge-n",
        egui::CursorIcon::ResizeVertical,
        egui::ResizeDirection::North,
    );
    resize_band(
        ui,
        egui::Rect::from_min_max(
            egui::pos2(window.left() + corner, window.bottom() - band),
            egui::pos2(window.right() - corner, window.bottom()),
        ),
        "edge-s",
        egui::CursorIcon::ResizeVertical,
        egui::ResizeDirection::South,
    );
    resize_band(
        ui,
        egui::Rect::from_min_max(
            egui::pos2(window.left(), below),
            egui::pos2(window.left() + band, window.bottom() - corner),
        ),
        "edge-w",
        egui::CursorIcon::ResizeHorizontal,
        egui::ResizeDirection::West,
    );
    resize_band(
        ui,
        egui::Rect::from_min_max(
            egui::pos2(window.right() - band, below),
            egui::pos2(window.right(), window.bottom() - corner),
        ),
        "edge-e",
        egui::CursorIcon::ResizeHorizontal,
        egui::ResizeDirection::East,
    );
    resize_band(
        ui,
        egui::Rect::from_min_size(window.left_top(), egui::vec2(corner, corner)),
        "edge-nw",
        egui::CursorIcon::ResizeNwSe,
        egui::ResizeDirection::NorthWest,
    );
    resize_band(
        ui,
        egui::Rect::from_min_size(
            egui::pos2(window.left(), window.bottom() - corner),
            egui::vec2(corner, corner),
        ),
        "edge-sw",
        egui::CursorIcon::ResizeNeSw,
        egui::ResizeDirection::SouthWest,
    );
    resize_band(
        ui,
        egui::Rect::from_min_size(
            egui::pos2(window.right() - corner, window.bottom() - corner),
            egui::vec2(corner, corner),
        ),
        "edge-se",
        egui::CursorIcon::ResizeNwSe,
        egui::ResizeDirection::SouthEast,
    );
    ui.painter().rect_stroke(
        window,
        0.0,
        egui::Stroke::new(1.0, HAIRLINE),
        egui::StrokeKind::Inside,
    );
}

#[cfg(not(windows))]
pub(super) fn window_resize(_ui: &mut egui::Ui, _window: egui::Rect) {}

#[cfg(windows)]
fn resize_band(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    salt: &str,
    cursor: egui::CursorIcon,
    direction: egui::ResizeDirection,
) {
    let response = ui
        .interact(rect, egui::Id::unique(salt), egui::Sense::drag())
        .on_hover_cursor(cursor);
    if response.drag_started_by(egui::PointerButton::Primary) {
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::BeginResize(direction));
    }
}
