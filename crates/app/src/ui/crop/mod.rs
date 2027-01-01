use pudduscroll_core::Crop;

mod interaction;
mod paint;

fn flip_crop(crop: Crop, flip_x: bool, flip_y: bool) -> Crop {
    Crop {
        x: if flip_x {
            (1.0 - crop.x - crop.w).clamp(0.0, 1.0)
        } else {
            crop.x
        },
        y: if flip_y {
            (1.0 - crop.y - crop.h).clamp(0.0, 1.0)
        } else {
            crop.y
        },
        w: crop.w,
        h: crop.h,
    }
}
