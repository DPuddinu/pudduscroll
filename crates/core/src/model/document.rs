use super::{
    AspectRatio, Crop, CropPreset, Handle, LayerMove, MAX_CANVASES, MIN_WIDTH, Photo, PhotoId,
    Placement, crop_rect_for_aspect, ordered_front_to_back, resize_uniform, retain_removed,
};

#[derive(Clone, Debug, PartialEq)]
pub struct Document {
    pub ratio: AspectRatio,
    pub canvas_count: usize,
    pub photos: Vec<Photo>,
    next_id: u64,
    next_z: i32,
}

impl Document {
    #[must_use]
    pub fn new(ratio: AspectRatio) -> Self {
        Self {
            ratio,
            canvas_count: 3,
            photos: Vec::new(),
            next_id: 1,
            next_z: 0,
        }
    }

    pub fn set_canvas_count(&mut self, count: usize) {
        self.canvas_count = count.clamp(1, MAX_CANVASES);
    }

    pub fn add_canvas(&mut self) -> bool {
        if self.canvas_count >= MAX_CANVASES {
            return false;
        }
        self.canvas_count += 1;
        true
    }

    pub fn remove_canvas(&mut self) -> bool {
        if self.canvas_count <= 1 {
            return false;
        }
        self.canvas_count -= 1;
        true
    }

    pub fn set_ratio(&mut self, ratio: AspectRatio) {
        if self.ratio == ratio {
            return;
        }
        let old_ratio = self.ratio.value();
        let new_ratio = ratio.value();
        for photo in &mut self.photos {
            let aspect = photo
                .crop
                .pixel_aspect(photo.image_width, photo.image_height);
            let old_h = photo.w * old_ratio / aspect;
            let new_h = photo.w * new_ratio / aspect;
            let center_y = photo.y + old_h * 0.5;
            photo.y = center_y - new_h * 0.5;
        }
        self.ratio = ratio;
    }

    pub fn add_photo(&mut self, name: &str, image_width: u32, image_height: u32) -> PhotoId {
        let id = PhotoId(self.next_id);
        self.next_id += 1;
        let crop = Crop::full();
        let ratio = self.ratio.value();
        let aspect = crop.pixel_aspect(image_width.max(1), image_height.max(1));
        let height_if_full_width = ratio / aspect;
        let (w, y) = if height_if_full_width <= 1.0 {
            (1.0, (1.0 - height_if_full_width) * 0.5)
        } else {
            (aspect / ratio, 0.0)
        };
        let slot = self.photos.len();
        let base = (slot % self.canvas_count.max(1)) as f32;
        let mut x = base + (1.0 - w) * 0.5;
        if slot >= self.canvas_count {
            x += 0.12 * (slot / self.canvas_count) as f32;
        }
        let z = self.next_z;
        self.next_z += 1;
        self.photos.push(Photo {
            id,
            name: name.to_string(),
            x,
            y,
            w,
            crop,
            preset: CropPreset::Original,
            z,
            image_width: image_width.max(1),
            image_height: image_height.max(1),
        });
        id
    }

    pub fn remove_photo(&mut self, id: PhotoId) -> bool {
        retain_removed(&mut self.photos, |photo| photo.id != id)
    }

    #[must_use]
    pub fn photo(&self, id: PhotoId) -> Option<&Photo> {
        self.photos.iter().find(|photo| photo.id == id)
    }

    pub fn set_box(&mut self, id: PhotoId, x: f32, y: f32, w: f32) {
        if let Some(photo) = self.photos.iter_mut().find(|photo| photo.id == id) {
            photo.x = x;
            photo.y = y;
            photo.w = w.max(MIN_WIDTH);
        }
    }

    pub fn resize_photo(
        &mut self,
        id: PhotoId,
        handle: Handle,
        pointer_x: f32,
        pointer_y: f32,
        origin: Placement,
    ) {
        let (x, y, w) = resize_uniform(
            origin.x, origin.y, origin.w, origin.h, handle, pointer_x, pointer_y,
        );
        self.set_box(id, x, y, w);
    }

    pub fn set_crop(&mut self, id: PhotoId, crop: Crop) {
        let ratio = self.ratio.value();
        let Some(photo) = self.photos.iter_mut().find(|photo| photo.id == id) else {
            return;
        };
        let old_h = photo.height(ratio);
        let center_y = photo.y + old_h * 0.5;
        photo.crop = crop.clamp();
        photo.preset = CropPreset::Freehand;
        let new_h = photo.height(ratio);
        photo.y = center_y - new_h * 0.5;
    }

    pub fn apply_crop_preset(&mut self, id: PhotoId, preset: CropPreset) {
        if preset == CropPreset::Freehand {
            if let Some(photo) = self.photos.iter_mut().find(|photo| photo.id == id) {
                photo.preset = CropPreset::Freehand;
            }
            return;
        }
        let Some(photo) = self.photo(id) else {
            return;
        };
        let crop = if preset == CropPreset::Original {
            Crop::full()
        } else {
            crop_rect_for_aspect(
                photo.image_width,
                photo.image_height,
                preset.target_aspect(),
            )
        };
        self.set_crop(id, crop);
        if let Some(photo) = self.photos.iter_mut().find(|photo| photo.id == id) {
            photo.preset = preset;
        }
    }

    pub fn move_layer(&mut self, id: PhotoId, movement: LayerMove) -> bool {
        let order = self
            .photos
            .iter()
            .map(|photo| (photo.z, photo.id))
            .collect();
        let Some(ids) = super::move_layer_order(order, id, movement, |photo_id| photo_id.0) else {
            return false;
        };
        for (index, photo_id) in ids.into_iter().enumerate() {
            if let Some(photo) = self.photos.iter_mut().find(|photo| photo.id == photo_id) {
                photo.z = index as i32;
            }
        }
        true
    }

    #[must_use]
    pub fn photos_front_to_back(&self) -> Vec<&Photo> {
        ordered_front_to_back(&self.photos, |photo| (photo.z, photo.id.0))
    }

    #[must_use]
    pub fn photo_at(&self, x: f32, y: f32) -> Option<PhotoId> {
        let ratio = self.ratio.value();
        self.photos
            .iter()
            .filter(|photo| {
                let h = photo.height(ratio);
                x >= photo.x && x <= photo.x + photo.w && y >= photo.y && y <= photo.y + h
            })
            .max_by_key(|photo| photo.z)
            .map(|photo| photo.id)
    }
}
