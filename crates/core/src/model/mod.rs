mod crop;
mod crop_resize;
mod document;
mod geometry;

pub use crop::*;
pub use crop_resize::*;
pub use document::*;
pub use geometry::*;

pub const MAX_CANVASES: usize = 20;
pub const DEFAULT_EXPORT_WIDTH: u32 = 1080;
pub const CANVAS_GRID: usize = 8;
pub const CANVAS_GRID_STEP: f32 = 1.0 / 8.0;
pub(crate) const MIN_WIDTH: f32 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AspectRatio {
    pub width: u32,
    pub height: u32,
}

impl AspectRatio {
    pub const SQUARE: Self = Self {
        width: 1,
        height: 1,
    };
    pub const FOUR_FIVE: Self = Self {
        width: 4,
        height: 5,
    };
    pub const THREE_FOUR: Self = Self {
        width: 3,
        height: 4,
    };
    pub const SIXTEEN_NINE: Self = Self {
        width: 16,
        height: 9,
    };
    pub const NINE_SIXTEEN: Self = Self {
        width: 9,
        height: 16,
    };

    #[must_use]
    pub fn value(self) -> f32 {
        self.width as f32 / self.height as f32
    }

    #[must_use]
    pub fn label(self) -> String {
        format!("{}:{}", self.width, self.height)
    }

    #[must_use]
    pub fn export_size(self, width: u32) -> (u32, u32) {
        let width = width.max(1);
        let height = ((width as u64 * self.height as u64) / self.width as u64) as u32;
        (width, height.max(1))
    }
}

pub const CANVAS_PRESETS: [AspectRatio; 5] = [
    AspectRatio::SQUARE,
    AspectRatio::FOUR_FIVE,
    AspectRatio::THREE_FOUR,
    AspectRatio::SIXTEEN_NINE,
    AspectRatio::NINE_SIXTEEN,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PhotoId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    N,
    S,
    E,
    W,
    Ne,
    Nw,
    Se,
    Sw,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerMove {
    Up,
    Down,
    Top,
    Bottom,
}

#[derive(Clone, Copy, Debug)]
pub struct Placement {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Photo {
    pub id: PhotoId,
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub crop: Crop,
    pub preset: CropPreset,
    pub z: i32,
    pub image_width: u32,
    pub image_height: u32,
}

impl Photo {
    #[must_use]
    pub fn height(&self, ratio: f32) -> f32 {
        let aspect = self.crop.pixel_aspect(self.image_width, self.image_height);
        self.w * ratio / aspect
    }

    #[must_use]
    pub fn placement(&self, ratio: f32) -> Placement {
        Placement {
            x: self.x,
            y: self.y,
            w: self.w,
            h: self.height(ratio),
        }
    }
}

#[must_use]
pub fn placed_pixel_aspect(photo: &Photo, ratio: f32) -> f32 {
    let h = photo.height(ratio).max(1e-6);
    (photo.w / h) * ratio
}

pub(super) fn anchor_start(anchor: f32, span: f32, forward: bool) -> f32 {
    if forward { anchor } else { anchor - span }
}

pub(crate) fn retain_removed<T>(items: &mut Vec<T>, keep: impl FnMut(&T) -> bool) -> bool {
    let before = items.len();
    items.retain(keep);
    items.len() != before
}

pub(crate) fn ordered_front_to_back<T>(items: &[T], key: impl Fn(&T) -> (i32, u64)) -> Vec<&T> {
    let mut ordered: Vec<&T> = items.iter().collect();
    ordered.sort_by_key(|item| std::cmp::Reverse(key(item)));
    ordered
}

pub(crate) fn move_layer_order<Id: Copy + Eq>(
    mut order: Vec<(i32, Id)>,
    id: Id,
    movement: LayerMove,
    raw: impl Fn(Id) -> u64,
) -> Option<Vec<Id>> {
    order.sort_by_key(|(z, item_id)| (*z, raw(*item_id)));
    let mut ids: Vec<Id> = order.into_iter().map(|(_, item_id)| item_id).collect();
    let pos = ids.iter().position(|item_id| *item_id == id)?;
    match movement {
        LayerMove::Up => {
            if pos + 1 >= ids.len() {
                return None;
            }
            ids.swap(pos, pos + 1);
        }
        LayerMove::Down => {
            if pos == 0 {
                return None;
            }
            ids.swap(pos, pos - 1);
        }
        LayerMove::Top => {
            if pos + 1 == ids.len() {
                return None;
            }
            let moved = ids.remove(pos);
            ids.push(moved);
        }
        LayerMove::Bottom => {
            if pos == 0 {
                return None;
            }
            let moved = ids.remove(pos);
            ids.insert(0, moved);
        }
    }
    Some(ids)
}
