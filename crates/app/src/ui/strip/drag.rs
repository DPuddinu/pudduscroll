use eframe::egui;

use crate::ui::draw::{cursor_for, screen_to_norm};
use crate::ui::{BgPan, Drag, PudduScrollApp};

#[derive(Clone, Copy)]
struct StripPointer {
    pressed: bool,
    down: bool,
    released: bool,
    press: Option<egui::Pos2>,
    interact: Option<egui::Pos2>,
    latest: Option<egui::Pos2>,
}

impl StripPointer {
    fn read(ctx: &egui::Context) -> Self {
        ctx.input(|input| {
            let pointer = &input.pointer;
            Self {
                pressed: pointer.primary_pressed(),
                down: pointer.primary_down(),
                released: pointer.primary_released(),
                press: pointer.press_origin(),
                interact: pointer.interact_pos(),
                latest: pointer.latest_pos(),
            }
        })
    }
}

impl PudduScrollApp {
    fn strip_interaction_blocked(&self) -> bool {
        self.export_open
            || self.overwrite_dir.is_some()
            || self.confirm.is_some()
            || self.library_resizing
    }

    fn stop_background_pan(&mut self, ctx: &egui::Context) {
        if self.bg_pan == Some(BgPan::Active) {
            ctx.stop_dragging();
        }
        self.bg_pan = None;
    }

    pub(in crate::ui) fn drag_frame(
        &mut self,
        ctx: &egui::Context,
        rect: egui::Rect,
        editor: egui::Rect,
        layer: egui::LayerId,
    ) {
        if self.strip_interaction_blocked() {
            self.bg_pan = None;
            return;
        }
        let pointer = StripPointer::read(ctx);
        let touch = ctx.input(egui::InputState::any_touches);
        let middle_down = ctx.input(|input| input.pointer.button_down(egui::PointerButton::Middle));
        if self.drag.is_none() && pointer.pressed && !middle_down {
            self.handle_strip_press(ctx, rect, editor, layer, pointer, touch);
        }
        if self.drag.is_some()
            && (pointer.down || pointer.released)
            && let Some(pos) = pointer.interact.or(pointer.latest).or(pointer.press)
        {
            self.update_drag(rect, pos);
        }
        let bg_panning = if self.drag.is_none() && pointer.down && !middle_down {
            self.handle_background_pan(ctx, pointer)
        } else {
            if !pointer.down {
                self.stop_background_pan(ctx);
            }
            false
        };
        self.apply_drag_cursor(ctx, rect, editor, pointer, middle_down || bg_panning);
        if pointer.released {
            self.stop_background_pan(ctx);
            self.finish_strip_drag(ctx);
        }
    }

    fn handle_strip_press(
        &mut self,
        ctx: &egui::Context,
        rect: egui::Rect,
        editor: egui::Rect,
        layer: egui::LayerId,
        pointer: StripPointer,
        touch: bool,
    ) {
        let Some(origin) = pointer.press.or(pointer.interact).or(pointer.latest) else {
            return;
        };
        if !editor.contains(origin) || ctx.layer_id_at(origin).is_some_and(|hit| hit != layer) {
            self.bg_pan = None;
            return;
        }
        self.clear_library_selection();
        let gesture = self.gesture_at(rect, origin);
        if touch && gesture.as_ref().is_none_or(is_finger_view) {
            self.active_canvas = self.canvas_index_at(rect, origin).or_else(|| {
                gesture
                    .as_ref()
                    .and_then(|drag| self.canvas_under_frame(drag.id()))
            });
            if self.active_canvas.is_none() {
                self.clear_frame_selection();
            }
            self.bg_pan = Some(BgPan::Armed(origin));
            return;
        }
        let frame_hit = self.hits_frame_or_handle(rect, origin);
        let plus_hit = self.plus_hit(origin);
        self.active_canvas = if let Some(drag) = gesture.as_ref() {
            self.canvas_under_frame(drag.id())
        } else if frame_hit && !plus_hit {
            let count = self.metrics().map_or(1, |(_, count)| count);
            let (nx, ny) = screen_to_norm(rect, count, origin);
            self.layout()
                .and_then(|layout| layout.frame_at(nx, ny))
                .and_then(|id| self.canvas_under_frame(id))
        } else {
            self.canvas_index_at(rect, origin)
        };
        if !plus_hit {
            self.begin_drag(rect, origin);
        }
        self.bg_pan = self.drag.is_none().then_some(BgPan::Armed(origin));
    }

    fn handle_background_pan(&mut self, ctx: &egui::Context, pointer: StripPointer) -> bool {
        let Some(state) = self.bg_pan else {
            return false;
        };
        if let BgPan::Armed(origin) = state {
            let Some(pos) = pointer.latest.or(pointer.interact) else {
                return false;
            };
            if pos.distance(origin) <= 6.0 {
                return false;
            }
            self.bg_pan = Some(BgPan::Active);
        }
        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
        ctx.set_dragged_id(egui::Id::unique("strip-pan"));
        let delta = ctx.input(|input| input.pointer.delta());
        if delta != egui::Vec2::ZERO {
            self.strip_pan += delta;
            self.center_strip = false;
            self.gesture = "view".to_string();
        }
        true
    }

    fn apply_drag_cursor(
        &self,
        ctx: &egui::Context,
        rect: egui::Rect,
        editor: egui::Rect,
        pointer: StripPointer,
        panning: bool,
    ) {
        match self.drag {
            Some(
                Drag::MoveFrame { .. }
                | Drag::Pan { .. }
                | Drag::Rotate { .. }
                | Drag::RotateFrame { .. },
            ) => {
                ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                if pointer.down {
                    ctx.set_dragged_id(egui::Id::unique("frame-gesture"));
                }
            }
            Some(Drag::ResizeFrame { handle, .. }) => {
                ctx.set_cursor_icon(cursor_for(handle));
                if pointer.down {
                    ctx.set_dragged_id(egui::Id::unique("frame-gesture"));
                }
            }
            None => {
                if panning {
                    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                    return;
                }
                let Some(pos) = pointer.latest.or(pointer.interact).or(pointer.press) else {
                    return;
                };
                if !editor.contains(pos) {
                    return;
                }
                if let Some(icon) = self.cursor_at(rect, pos) {
                    ctx.set_cursor_icon(icon);
                }
            }
        }
    }

    fn finish_strip_drag(&mut self, ctx: &egui::Context) {
        let Some(drag) = self.drag.take() else {
            return;
        };
        match drag {
            Drag::Pan { .. } => self.gesture = "pan".to_string(),
            Drag::Rotate { .. } => {
                self.gesture = "rotate".to_string();
            }
            Drag::RotateFrame { id } => {
                self.gesture = "rotate".to_string();
                self.active_canvas = self.canvas_under_frame(id);
            }
            Drag::MoveFrame { id, .. } => {
                if self.snap_to_grid {
                    self.snap_released_frame(id);
                    self.gesture = "snap".to_string();
                } else {
                    self.gesture = "frame".to_string();
                }
                if let Some(layout) = self.layout_mut() {
                    layout.elevate_frame_over_overlapping(id);
                }
                self.active_canvas = self.canvas_under_frame(id);
            }
            Drag::ResizeFrame { id, handle, .. } => {
                if self.snap_to_grid {
                    self.snap_released_resize(id, handle);
                    self.gesture = "snap".to_string();
                } else {
                    self.gesture = "frame".to_string();
                }
                self.active_canvas = self.canvas_under_frame(id);
            }
        }
        self.seal_drag();
        self.note_geometry();
        ctx.stop_dragging();
    }
}

fn is_finger_view(drag: &Drag) -> bool {
    matches!(drag, Drag::MoveFrame { .. } | Drag::Pan { .. })
}
