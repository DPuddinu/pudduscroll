pub(super) const MIN_CROP: f32 = 0.02;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crop {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Crop {
    #[must_use]
    pub fn full() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            w: 1.0,
            h: 1.0,
        }
    }

    #[must_use]
    pub fn clamp(self) -> Self {
        let w = self.w.clamp(MIN_CROP, 1.0);
        let h = self.h.clamp(MIN_CROP, 1.0);
        Self {
            x: self.x.clamp(0.0, 1.0 - w),
            y: self.y.clamp(0.0, 1.0 - h),
            w,
            h,
        }
    }

    #[must_use]
    pub fn pixel_aspect(self, image_w: u32, image_h: u32) -> f32 {
        let pw = (self.w * image_w as f32).max(1.0);
        let ph = (self.h * image_h as f32).max(1.0);
        pw / ph
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CropPreset {
    Original,
    Square,
    FourFive,
    ThreeFour,
    ThreeTwo,
    SixteenNine,
    NineSixteen,
    Freehand,
}

impl CropPreset {
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            CropPreset::Original => "Original",
            CropPreset::Square => "1:1",
            CropPreset::FourFive => "4:5",
            CropPreset::ThreeFour => "3:4",
            CropPreset::ThreeTwo => "3:2",
            CropPreset::SixteenNine => "16:9",
            CropPreset::NineSixteen => "9:16",
            CropPreset::Freehand => "Freehand",
        }
    }

    #[must_use]
    pub fn target_aspect(self) -> f32 {
        match self {
            CropPreset::Square | CropPreset::Original | CropPreset::Freehand => 1.0,
            CropPreset::FourFive => 4.0 / 5.0,
            CropPreset::ThreeFour => 3.0 / 4.0,
            CropPreset::ThreeTwo => 3.0 / 2.0,
            CropPreset::SixteenNine => 16.0 / 9.0,
            CropPreset::NineSixteen => 9.0 / 16.0,
        }
    }
}

pub const CROP_PRESETS: [CropPreset; 8] = [
    CropPreset::Original,
    CropPreset::Square,
    CropPreset::FourFive,
    CropPreset::ThreeFour,
    CropPreset::ThreeTwo,
    CropPreset::SixteenNine,
    CropPreset::NineSixteen,
    CropPreset::Freehand,
];

#[must_use]
pub fn crop_rect_for_aspect(image_w: u32, image_h: u32, target_aspect: f32) -> Crop {
    let image_aspect = image_w.max(1) as f32 / image_h.max(1) as f32;
    if image_aspect > target_aspect {
        let w = (target_aspect / image_aspect).clamp(MIN_CROP, 1.0);
        Crop {
            x: (1.0 - w) * 0.5,
            y: 0.0,
            w,
            h: 1.0,
        }
    } else {
        let h = (image_aspect / target_aspect).clamp(MIN_CROP, 1.0);
        Crop {
            x: 0.0,
            y: (1.0 - h) * 0.5,
            w: 1.0,
            h,
        }
    }
}

#[must_use]
pub fn crop_lock_ratio(preset: CropPreset, image_w: u32, image_h: u32) -> Option<f32> {
    match preset {
        CropPreset::Freehand => None,
        CropPreset::Original => Some(1.0),
        preset => {
            let iw = image_w.max(1) as f32;
            let ih = image_h.max(1) as f32;
            Some((preset.target_aspect() * ih / iw).max(1.0e-4))
        }
    }
}

#[must_use]
pub fn begin_crop_rect(current: Crop, preset: CropPreset, image_w: u32, image_h: u32) -> Crop {
    let current = current.clamp();
    if preset == CropPreset::Freehand || crop_matches_preset(current, preset, image_w, image_h) {
        return current;
    }
    if preset == CropPreset::Original {
        return Crop::full();
    }
    crop_rect_for_aspect(image_w, image_h, preset.target_aspect())
}

fn crop_matches_preset(crop: Crop, preset: CropPreset, image_w: u32, image_h: u32) -> bool {
    let target = match preset {
        CropPreset::Freehand => return true,
        CropPreset::Original => image_w.max(1) as f32 / image_h.max(1) as f32,
        preset => preset.target_aspect(),
    };
    let actual = crop.pixel_aspect(image_w, image_h);
    (actual - target).abs() <= 0.02 * target.max(1.0)
}

#[must_use]
pub fn move_crop_inside(crop: Crop, x: f32, y: f32) -> Crop {
    let crop = crop.clamp();
    Crop {
        x: x.clamp(0.0, (1.0 - crop.w).max(0.0)),
        y: y.clamp(0.0, (1.0 - crop.h).max(0.0)),
        w: crop.w,
        h: crop.h,
    }
}
