use crate::frame_math::point_in_frame;
use crate::{AspectRatio, MAX_CANVASES, MIN_WIDTH};

use super::geometry::frame_on_canvas;
use super::{Frame, FrameId, normalize_rotation};

#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub ratio: AspectRatio,
    pub canvas_count: usize,
    pub frames: Vec<Frame>,
    pub(super) next_id: u64,
    pub(super) next_z: i32,
}

impl Layout {
    #[must_use]
    pub fn new(ratio: AspectRatio) -> Self {
        Self {
            ratio,
            canvas_count: 1,
            frames: Vec::new(),
            next_id: 1,
            next_z: 0,
        }
    }

    pub fn set_canvas_count(&mut self, count: usize) {
        self.canvas_count = count.clamp(1, MAX_CANVASES);
    }

    pub fn add_canvas(&mut self) -> bool {
        self.insert_canvas(self.canvas_count)
    }

    pub fn add_canvas_left(&mut self) -> bool {
        self.insert_canvas(0)
    }

    pub fn insert_canvas(&mut self, index: usize) -> bool {
        if self.canvas_count >= MAX_CANVASES {
            return false;
        }
        let index = index.min(self.canvas_count);
        if index < self.canvas_count {
            let boundary = index as f32;
            for frame in &mut self.frames {
                if index == 0 || frame.x >= boundary {
                    frame.x += 1.0;
                }
            }
        }
        self.canvas_count += 1;
        true
    }

    pub fn remove_canvases(&mut self, indices: &[usize]) -> Option<Vec<FrameId>> {
        let mut gone = indices
            .iter()
            .copied()
            .filter(|index| *index < self.canvas_count)
            .collect::<Vec<_>>();
        gone.sort_unstable();
        gone.dedup();
        if gone.is_empty() || self.canvas_count - gone.len() < 1 {
            return None;
        }
        let ratio = self.ratio.value();
        let removed = self
            .frames
            .iter()
            .filter(|frame| {
                gone.iter()
                    .any(|index| frame_on_canvas(frame, *index, ratio))
            })
            .map(|frame| frame.id)
            .collect();
        self.frames.retain(|frame| {
            !gone
                .iter()
                .any(|index| frame_on_canvas(frame, *index, ratio))
        });
        for frame in &mut self.frames {
            let start = frame.x.floor() as i32;
            let shift = gone.iter().filter(|index| (**index as i32) < start).count() as f32;
            frame.x -= shift;
        }
        self.canvas_count -= gone.len();
        Some(removed)
    }

    #[must_use]
    pub fn adjacent_frame(&self, id: FrameId, to_the_right: bool) -> Option<FrameId> {
        let x = self.frame(id)?.x;
        let neighbor = if to_the_right {
            self.frames
                .iter()
                .filter(|other| other.id != id && other.x > x)
                .min_by(|a, b| {
                    a.x.total_cmp(&b.x)
                        .then(b.z.cmp(&a.z))
                        .then(a.id.0.cmp(&b.id.0))
                })
        } else {
            self.frames
                .iter()
                .filter(|other| other.id != id && other.x < x)
                .max_by(|a, b| {
                    a.x.total_cmp(&b.x)
                        .then(a.z.cmp(&b.z))
                        .then(b.id.0.cmp(&a.id.0))
                })
        }?;
        Some(neighbor.id)
    }

    #[must_use]
    pub fn can_move_frame(&self, id: FrameId, to_the_right: bool) -> bool {
        self.empty_step_canvas(id, to_the_right).is_some()
            || self.adjacent_frame(id, to_the_right).is_some()
    }

    pub fn move_frame(&mut self, id: FrameId, to_the_right: bool) -> bool {
        if self.empty_step_canvas(id, to_the_right).is_some() {
            let delta = if to_the_right { 1.0 } else { -1.0 };
            if let Some(frame) = self.frame_mut(id) {
                frame.x += delta;
                return true;
            }
            return false;
        }
        let Some(neighbor_id) = self.adjacent_frame(id, to_the_right) else {
            return false;
        };
        let anchor = if to_the_right {
            self.frame(id).map(|frame| frame.x)
        } else {
            self.frame(neighbor_id).map(|frame| frame.x)
        };
        let Some(anchor) = anchor else {
            return false;
        };
        let new_left = if to_the_right { neighbor_id } else { id };
        let new_right = if to_the_right { id } else { neighbor_id };
        let Some(width) = self.frame(new_left).map(|frame| frame.w) else {
            return false;
        };
        if let Some(frame) = self.frame_mut(new_left) {
            frame.x = anchor;
        }
        if let Some(frame) = self.frame_mut(new_right) {
            frame.x = anchor + width;
        }
        true
    }

    fn empty_step_canvas(&self, id: FrameId, to_the_right: bool) -> Option<usize> {
        let frame = self.frame(id)?;
        let ratio = self.ratio.value();
        let on_canvas = |index: usize| frame_on_canvas(frame, index, ratio);
        let next = if to_the_right {
            (0..self.canvas_count)
                .rfind(|index| on_canvas(*index))
                .map_or_else(
                    || (frame.x + frame.w).ceil() as i32,
                    |index| index as i32 + 1,
                )
        } else {
            (0..self.canvas_count)
                .find(|index| on_canvas(*index))
                .map_or_else(|| frame.x.floor() as i32 - 1, |index| index as i32 - 1)
        };
        if next < 0 || next as usize >= self.canvas_count {
            return None;
        }
        let canvas = next as usize;
        let occupied = self
            .frames
            .iter()
            .any(|other| other.id != id && frame_on_canvas(other, canvas, ratio));
        (!occupied).then_some(canvas)
    }

    pub fn set_ratio(&mut self, ratio: AspectRatio) {
        self.ratio = ratio;
    }

    pub fn restore_frame(&mut self, mut frame: Frame) {
        frame.w = frame.w.max(MIN_WIDTH);
        frame.h = frame.h.max(MIN_WIDTH);
        frame.rotation = normalize_rotation(frame.rotation);
        frame.border = frame.border.clamp(0.0, 1.0);
        self.next_id = self.next_id.max(frame.id.0.saturating_add(1));
        self.next_z = self.next_z.max(frame.z.saturating_add(1));
        self.frames.push(frame);
    }

    pub fn add_frame(&mut self, canvas: usize) -> FrameId {
        let id = FrameId(self.next_id);
        self.next_id += 1;
        let count = self.canvas_count.max(1);
        let slot = canvas.min(count - 1);
        let z = self.next_z;
        self.next_z += 1;
        self.frames.push(Frame {
            id,
            x: slot as f32,
            y: 0.0,
            w: 1.0,
            h: 1.0,
            rotation: 0.0,
            z,
            border: 0.0,
            border_color: [255, 255, 255, 255],
            photo: None,
        });
        id
    }

    pub fn remove_frame(&mut self, id: FrameId) -> bool {
        crate::model::retain_removed(&mut self.frames, |frame| frame.id != id)
    }

    #[must_use]
    pub fn frame(&self, id: FrameId) -> Option<&Frame> {
        self.frames.iter().find(|frame| frame.id == id)
    }

    pub fn frame_mut(&mut self, id: FrameId) -> Option<&mut Frame> {
        self.frames.iter_mut().find(|frame| frame.id == id)
    }

    #[must_use]
    pub fn frame_at(&self, x: f32, y: f32) -> Option<FrameId> {
        let ratio = self.ratio.value();
        self.frames
            .iter()
            .filter(|frame| point_in_frame(frame, ratio, x, y))
            .max_by_key(|frame| frame.z)
            .map(|frame| frame.id)
    }
}
