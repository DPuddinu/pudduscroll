use crate::overlap::{bounds_overlap, frame_world_bounds};
use crate::{Crop, CropPreset, LayerMove, MIN_WIDTH};

use super::cover::zoom_about;
use super::{Flip, Frame, FrameId, FramePhoto, Layout, MIN_PHOTO_ZOOM, Turn, normalize_rotation};

impl Layout {
    pub fn set_border(&mut self, id: FrameId, border: f32) {
        if let Some(frame) = self.frame_mut(id) {
            frame.border = border.clamp(0.0, 1.0);
        }
    }

    pub fn set_border_color(&mut self, id: FrameId, color: [u8; 4]) {
        if let Some(frame) = self.frame_mut(id) {
            frame.border_color = color;
        }
    }

    pub fn set_frame_rect(&mut self, id: FrameId, x: f32, y: f32, w: f32, h: f32) {
        if let Some(frame) = self.frame_mut(id) {
            frame.x = x;
            frame.y = y;
            frame.w = w.max(MIN_WIDTH);
            frame.h = h.max(MIN_WIDTH);
        }
    }

    pub fn set_frame_aspect(&mut self, id: FrameId, pixel_aspect: f32) {
        let ratio = self.ratio.value().max(1.0e-4);
        let Some(frame) = self.frame_mut(id) else {
            return;
        };
        let pixel_aspect = pixel_aspect.max(0.05);
        let h = (frame.w * ratio / pixel_aspect).max(MIN_WIDTH);
        let cy = frame.y + frame.h * 0.5;
        frame.h = h;
        frame.y = cy - h * 0.5;
    }

    pub fn fill_frame(&mut self, id: FrameId, name: &str, image_width: u32, image_height: u32) {
        let Some(frame) = self.frame_mut(id) else {
            return;
        };
        frame.photo = Some(FramePhoto {
            name: name.to_string(),
            image_width: image_width.max(1),
            image_height: image_height.max(1),
            pan_x: 0.5,
            pan_y: 0.5,
            zoom: MIN_PHOTO_ZOOM,
            crop: Crop::full(),
            preset: CropPreset::Original,
            rotation: 0.0,
            flip_x: false,
            flip_y: false,
        });
    }

    pub fn clear_photo(&mut self, id: FrameId) -> bool {
        let Some(frame) = self.frame_mut(id) else {
            return false;
        };
        if frame.photo.is_none() {
            return false;
        }
        frame.photo = None;
        true
    }

    pub fn set_photo_crop(&mut self, id: FrameId, crop: Crop, preset: CropPreset) {
        if let Some(photo) = self.frame_mut(id).and_then(|frame| frame.photo.as_mut()) {
            photo.crop = crop.clamp();
            photo.preset = preset;
        }
    }

    pub fn set_pan(&mut self, id: FrameId, pan_x: f32, pan_y: f32) {
        if let Some(photo) = self.frame_mut(id).and_then(|frame| frame.photo.as_mut()) {
            photo.pan_x = pan_x.clamp(0.0, 1.0);
            photo.pan_y = pan_y.clamp(0.0, 1.0);
        }
    }

    pub fn zoom_photo(&mut self, id: FrameId, x: f32, y: f32, factor: f32) {
        let ratio = self.ratio.value();
        let Some(frame) = self.frame(id).cloned() else {
            return;
        };
        let (zoom, pan_x, pan_y) = zoom_about(&frame, ratio, x, y, factor);
        let Some(photo) = self.frame_mut(id).and_then(|frame| frame.photo.as_mut()) else {
            return;
        };
        photo.zoom = zoom;
        photo.pan_x = pan_x;
        photo.pan_y = pan_y;
    }

    pub fn turn_photo(&mut self, id: FrameId, turn: Turn) {
        let Some(photo) = self.frame_mut(id).and_then(|frame| frame.photo.as_mut()) else {
            return;
        };
        let delta = match turn {
            Turn::Clockwise => std::f32::consts::FRAC_PI_2,
            Turn::Counterclockwise => -std::f32::consts::FRAC_PI_2,
        };
        photo.rotation = normalize_rotation(photo.rotation + delta);
    }

    pub fn set_rotation(&mut self, id: FrameId, radians: f32) {
        if !radians.is_finite() {
            return;
        }
        if let Some(photo) = self.frame_mut(id).and_then(|frame| frame.photo.as_mut()) {
            photo.rotation = normalize_rotation(radians);
        }
    }

    pub fn flip_photo(&mut self, id: FrameId, flip: Flip) {
        let Some(photo) = self.frame_mut(id).and_then(|frame| frame.photo.as_mut()) else {
            return;
        };
        match flip {
            Flip::Horizontal => {
                photo.flip_x = !photo.flip_x;
                photo.pan_x = (1.0 - photo.pan_x).clamp(0.0, 1.0);
            }
            Flip::Vertical => {
                photo.flip_y = !photo.flip_y;
                photo.pan_y = (1.0 - photo.pan_y).clamp(0.0, 1.0);
            }
        }
        photo.rotation = normalize_rotation(-photo.rotation);
    }

    pub fn turn_frame(&mut self, id: FrameId, turn: Turn) {
        let Some(frame) = self.frame_mut(id) else {
            return;
        };
        let delta = match turn {
            Turn::Clockwise => std::f32::consts::FRAC_PI_2,
            Turn::Counterclockwise => -std::f32::consts::FRAC_PI_2,
        };
        frame.rotation = normalize_rotation(frame.rotation + delta);
    }

    pub fn set_frame_rotation(&mut self, id: FrameId, radians: f32) {
        if !radians.is_finite() {
            return;
        }
        if let Some(frame) = self.frame_mut(id) {
            frame.rotation = normalize_rotation(radians);
        }
    }

    pub fn move_layer(&mut self, id: FrameId, movement: LayerMove) -> bool {
        let order = self
            .frames
            .iter()
            .map(|frame| (frame.z, frame.id))
            .collect();
        let Some(ids) = crate::model::move_layer_order(order, id, movement, |frame_id| frame_id.0)
        else {
            return false;
        };
        for (index, frame_id) in ids.into_iter().enumerate() {
            if let Some(frame) = self.frames.iter_mut().find(|frame| frame.id == frame_id) {
                frame.z = index as i32;
            }
        }
        true
    }

    pub fn move_layer_to_front_index(&mut self, id: FrameId, front_index: usize) -> bool {
        let mut order: Vec<(i32, FrameId)> = self
            .frames
            .iter()
            .map(|frame| (frame.z, frame.id))
            .collect();
        order.sort_by_key(|(z, frame_id)| std::cmp::Reverse((*z, frame_id.0)));
        let mut ids: Vec<FrameId> = order.into_iter().map(|(_, frame_id)| frame_id).collect();
        let Some(pos) = ids.iter().position(|frame_id| *frame_id == id) else {
            return false;
        };
        let target = front_index.min(ids.len().saturating_sub(1));
        if pos == target {
            return false;
        }
        let moved = ids.remove(pos);
        ids.insert(target, moved);
        let len = ids.len();
        for (index, frame_id) in ids.into_iter().enumerate() {
            if let Some(frame) = self.frames.iter_mut().find(|frame| frame.id == frame_id) {
                frame.z = (len - 1 - index) as i32;
            }
        }
        self.next_z = self.next_z.max(len as i32);
        true
    }

    pub fn elevate_frame_over_overlapping(&mut self, id: FrameId) -> bool {
        let ratio = self.ratio.value();
        let Some(dragged) = self.frame(id) else {
            return false;
        };
        let dragged_bounds = frame_world_bounds(dragged, ratio);
        let mut order: Vec<(i32, FrameId)> = self
            .frames
            .iter()
            .map(|frame| (frame.z, frame.id))
            .collect();
        order.sort_by_key(|(z, frame_id)| (*z, frame_id.0));
        let mut ids: Vec<FrameId> = order.into_iter().map(|(_, frame_id)| frame_id).collect();
        let Some(dragged_pos) = ids.iter().position(|frame_id| *frame_id == id) else {
            return false;
        };
        let Some(top_overlap_pos) = ids
            .iter()
            .enumerate()
            .filter(|(pos, frame_id)| {
                *pos > dragged_pos
                    && self.frame(**frame_id).is_some_and(|other| {
                        bounds_overlap(dragged_bounds, frame_world_bounds(other, ratio))
                    })
            })
            .map(|(pos, _)| pos)
            .max()
        else {
            return false;
        };
        let moved = ids.remove(dragged_pos);
        ids.insert(top_overlap_pos, moved);
        let len = ids.len();
        for (index, frame_id) in ids.into_iter().enumerate() {
            if let Some(frame) = self.frames.iter_mut().find(|frame| frame.id == frame_id) {
                frame.z = index as i32;
            }
        }
        self.next_z = self.next_z.max(len as i32);
        true
    }

    #[must_use]
    pub fn frames_front_to_back(&self) -> Vec<&Frame> {
        crate::model::ordered_front_to_back(&self.frames, |frame| (frame.z, frame.id.0))
    }
}
