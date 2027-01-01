mod render;
#[cfg(test)]
mod tests;

use std::time::Duration;

use eframe::egui;

use super::PudduScrollApp;
use render::{show_toast_area, toast_inset};

const TOAST_LIFE: Duration = Duration::from_millis(4_000);
const TOAST_GAP: f32 = 14.0;
const TOAST_LIMIT: usize = 3;
const TOAST_OMEGA: f32 = 27.2;

#[derive(Debug)]
struct Toast {
    id: u64,
    text: String,
    life: Option<Duration>,
    undo: bool,
    open: bool,
    motion: Spring,
}

#[derive(Debug, Default)]
struct Spring {
    value: f32,
    velocity: f32,
}

impl Spring {
    fn step(&mut self, target: f32, dt: f32) -> bool {
        let dt = dt.clamp(0.0, 0.1);
        if dt <= 0.0 {
            return !self.resting(target);
        }
        let y0 = self.value - target;
        let v0 = self.velocity;
        let decay = (-TOAST_OMEGA * dt).exp();
        let kick = v0 + TOAST_OMEGA * y0;
        self.value = target + (y0 + kick * dt) * decay;
        self.velocity = (v0 - TOAST_OMEGA * kick * dt) * decay;
        if self.resting(target) {
            self.value = target;
            self.velocity = 0.0;
            return false;
        }
        true
    }

    fn resting(&self, target: f32) -> bool {
        (self.value - target).abs() < 0.001 && self.velocity.abs() < 0.02
    }
}

#[derive(Debug, Default)]
pub(super) struct Toaster {
    next: u64,
    items: Vec<Toast>,
    hover: bool,
}

impl Toaster {
    fn push(&mut self, text: String, life: Option<Duration>, undo: bool) {
        if text.is_empty() {
            return;
        }
        if let Some(toast) = self.items.iter_mut().find(|toast| toast.text == text) {
            toast.life = life;
            toast.undo = undo;
            toast.open = true;
            return;
        }
        if self.items.iter().filter(|toast| toast.open).count() >= TOAST_LIMIT
            && let Some(oldest) = self.items.iter_mut().find(|toast| toast.open)
        {
            oldest.open = false;
        }
        let id = self.next;
        self.next = self.next.wrapping_add(1);
        self.items.push(Toast {
            id,
            text,
            life,
            undo,
            open: true,
            motion: Spring::default(),
        });
    }

    fn close_undo(&mut self) {
        for toast in &mut self.items {
            if toast.undo {
                toast.open = false;
            }
        }
    }

    fn tick(&mut self, ctx: &egui::Context) {
        if self.hover || !ctx.input(|input| input.focused) {
            return;
        }
        let step = Duration::from_secs_f32(ctx.input(|input| input.stable_dt).max(0.0));
        for toast in &mut self.items {
            if !toast.open {
                continue;
            }
            let Some(life) = toast.life.as_mut() else {
                continue;
            };
            *life = life.saturating_sub(step);
            if life.is_zero() {
                toast.open = false;
            }
        }
    }

    fn show(&mut self, ctx: &egui::Context) -> bool {
        self.tick(ctx);
        if self.items.is_empty() {
            self.hover = false;
            return false;
        }
        let focused = ctx.input(|input| input.focused);
        let dt = ctx.input(|input| input.stable_dt);
        let mut hover = false;
        let mut undo = false;
        let mut dismiss = Vec::new();
        let mut finished = Vec::new();
        let mut follow = false;
        let inset = toast_inset();
        let mut offset_y = inset.y;
        for index in (0..self.items.len()).rev() {
            let toast = &mut self.items[index];
            let target = if toast.open { 1.0 } else { 0.0 };
            follow |= toast.motion.step(target, dt);
            if !toast.open && toast.motion.resting(0.0) {
                finished.push(toast.id);
                continue;
            }
            let shown = toast.motion.value.clamp(0.0, 1.0);
            let outcome = show_toast_area(
                ctx,
                toast.id,
                &toast.text,
                toast.undo,
                shown,
                inset.x,
                offset_y,
            );
            hover |= outcome.hover;
            undo |= outcome.undo;
            if outcome.dismiss {
                dismiss.push(toast.id);
            }
            offset_y += outcome.height + TOAST_GAP;
        }
        for id in dismiss {
            if let Some(toast) = self.items.iter_mut().find(|toast| toast.id == id) {
                toast.open = false;
            }
        }
        self.items.retain(|toast| !finished.contains(&toast.id));
        self.hover = hover;
        let active_timer = self
            .items
            .iter()
            .any(|toast| toast.open && toast.life.is_some());
        if follow || (focused && !hover && active_timer) {
            ctx.request_repaint();
        }
        undo
    }
}

impl PudduScrollApp {
    pub(super) fn toast(&mut self, message: impl Into<String>) {
        self.toaster.push(message.into(), Some(TOAST_LIFE), false);
    }

    pub(super) fn toast_undo(&mut self, message: impl Into<String>) {
        self.toaster.push(message.into(), Some(TOAST_LIFE), true);
    }

    pub(super) fn toast_persist(&mut self, message: impl Into<String>) {
        self.toaster.push(message.into(), None, false);
    }

    pub(super) fn dismiss_undo_toasts(&mut self) {
        self.toaster.close_undo();
    }

    pub(super) fn show_toasts(&mut self, ctx: &egui::Context) {
        if self.toaster.show(ctx) {
            self.undo_edit(ctx);
        }
    }
}
