use std::collections::VecDeque;

use crate::image::{Image, dist_sq, rgb};

const ABSORB_SLACK: i32 = 80;
const MIN_SIDE: u32 = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PxRect {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

impl PxRect {
    #[must_use]
    pub fn right(self) -> i32 {
        self.x + self.w as i32
    }

    #[must_use]
    pub fn bottom(self) -> i32 {
        self.y + self.h as i32
    }
}

#[derive(Clone, Debug)]
pub struct Scene<'a> {
    pub image: &'a Image,
    pub background: [u8; 3],
    pub items: Vec<PxRect>,
}

impl<'a> Scene<'a> {
    #[must_use]
    pub fn read(image: &'a Image) -> Self {
        let background = background(image);
        let items = list_items(image);
        Self {
            image,
            background,
            items,
        }
    }
}

pub(crate) fn bands(items: &[PxRect], horizontal: bool) -> Vec<Vec<usize>> {
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.sort_by(|&left, &right| {
        let a = items[left];
        let b = items[right];
        if horizontal {
            a.y.cmp(&b.y).then(a.x.cmp(&b.x))
        } else {
            a.x.cmp(&b.x).then(a.y.cmp(&b.y))
        }
    });
    let mut groups = Vec::<Vec<usize>>::new();
    for index in order {
        if let Some(group) = groups
            .last_mut()
            .filter(|group| shares_track(items, group, index, horizontal))
        {
            group.push(index);
        } else {
            groups.push(vec![index]);
        }
    }
    groups
}

fn shares_track(items: &[PxRect], group: &[usize], index: usize, horizontal: bool) -> bool {
    let item = items[index];
    let (start, end) = span(item, horizontal);
    let mut group_start = i32::MAX;
    let mut group_end = i32::MIN;
    for &other in group {
        let (other_start, other_end) = span(items[other], horizontal);
        group_start = group_start.min(other_start);
        group_end = group_end.max(other_end);
    }
    let overlap = (group_end.min(end) - group_start.max(start)).max(0);
    let smaller = (group_end - group_start).min(end - start).max(1);
    overlap * 2 > smaller
}

fn span(rect: PxRect, horizontal: bool) -> (i32, i32) {
    if horizontal {
        (rect.y, rect.bottom())
    } else {
        (rect.x, rect.right())
    }
}

fn background(image: &Image) -> [u8; 3] {
    let width = image.width() as i32;
    let height = image.height() as i32;
    if width == 0 || height == 0 {
        return [0, 0, 0];
    }
    let mut counts: Vec<([u8; 3], u32)> = Vec::new();
    let mut add = |x: i32, y: i32| {
        let color = quant(rgb(image.get(x, y)));
        if let Some((_, count)) = counts.iter_mut().find(|(known, _)| *known == color) {
            *count += 1;
        } else {
            counts.push((color, 1));
        }
    };
    for x in 0..width {
        add(x, 0);
        if height > 1 {
            add(x, height - 1);
        }
    }
    for y in 1..height.saturating_sub(1) {
        add(0, y);
        if width > 1 {
            add(width - 1, y);
        }
    }
    counts
        .into_iter()
        .max_by_key(|(_, count)| *count)
        .map_or([0, 0, 0], |(color, _)| color)
}

fn quant(color: [u8; 3]) -> [u8; 3] {
    color.map(|channel| channel / 8 * 8)
}

pub(crate) fn fill_color(image: &Image, bounds: PxRect) -> [u8; 3] {
    let mut counts: Vec<([u8; 3], u32)> = Vec::new();
    for depth in [2, 4, 8, 12] {
        for color in edge_samples(image, bounds, depth) {
            let key = quant(color);
            if let Some((_, count)) = counts.iter_mut().find(|(known, _)| *known == key) {
                *count += 1;
            } else {
                counts.push((key, 1));
            }
        }
    }
    counts
        .into_iter()
        .max_by_key(|(_, count)| *count)
        .map_or([0, 0, 0], |(color, _)| color)
}

fn edge_samples(image: &Image, bounds: PxRect, depth: i32) -> [[u8; 3]; 4] {
    let cx = bounds.x + bounds.w as i32 / 2;
    let cy = bounds.y + bounds.h as i32 / 2;
    [
        rgb(image.get(cx, bounds.y + depth)),
        rgb(image.get(cx, bounds.bottom() - 1 - depth)),
        rgb(image.get(bounds.x + depth, cy)),
        rgb(image.get(bounds.right() - 1 - depth, cy)),
    ]
}

pub(crate) fn interior(
    image: &Image,
    bounds: PxRect,
    background: [u8; 3],
    fill: [u8; 3],
    fill_slack: i32,
    max_depth: i32,
    inset: i32,
) -> PxRect {
    let top = edge_depth(
        image, bounds, background, fill, fill_slack, max_depth, true, true,
    ) + inset;
    let bottom = edge_depth(
        image, bounds, background, fill, fill_slack, max_depth, true, false,
    ) + inset;
    let left = edge_depth(
        image, bounds, background, fill, fill_slack, max_depth, false, true,
    ) + inset;
    let right = edge_depth(
        image, bounds, background, fill, fill_slack, max_depth, false, false,
    ) + inset;
    PxRect {
        x: bounds.x + left,
        y: bounds.y + top,
        w: (bounds.w as i32 - left - right).max(0) as u32,
        h: (bounds.h as i32 - top - bottom).max(0) as u32,
    }
}

#[allow(
    clippy::too_many_arguments,
    reason = "edge scan coordinates and thresholds"
)]
fn edge_depth(
    image: &Image,
    bounds: PxRect,
    background: [u8; 3],
    fill: [u8; 3],
    fill_slack: i32,
    max_depth: i32,
    horizontal: bool,
    leading: bool,
) -> i32 {
    let center_x = bounds.x + bounds.w as i32 / 2;
    let center_y = bounds.y + bounds.h as i32 / 2;
    let limit = if horizontal {
        bounds.h as i32
    } else {
        bounds.w as i32
    };
    let limit = limit.min(max_depth);
    for step in 0..limit {
        let (x, y) = match (horizontal, leading) {
            (true, true) => (center_x, bounds.y + step),
            (true, false) => (center_x, bounds.bottom() - 1 - step),
            (false, true) => (bounds.x + step, center_y),
            (false, false) => (bounds.right() - 1 - step, center_y),
        };
        let color = rgb(image.get(x, y));
        if dist_sq(color, background) <= fill_slack {
            continue;
        }
        if dist_sq(color, fill) <= fill_slack {
            return step;
        }
    }
    limit
}

fn absorb_background(image: &Image, width: i32, height: i32) -> Vec<bool> {
    let index = |x: i32, y: i32| (y * width + x) as usize;
    let mut absorbed = vec![false; (width * height) as usize];
    let mut queue = VecDeque::new();
    let push = |queue: &mut VecDeque<(i32, i32, [u8; 3])>,
                absorbed: &mut [bool],
                x: i32,
                y: i32,
                seed: [u8; 3]| {
        if x < 0 || y < 0 || x >= width || y >= height {
            return;
        }
        let slot = index(x, y);
        if absorbed[slot] || dist_sq(rgb(image.get(x, y)), seed) > ABSORB_SLACK {
            return;
        }
        absorbed[slot] = true;
        queue.push_back((x, y, seed));
    };
    for x in 0..width {
        push(&mut queue, &mut absorbed, x, 0, rgb(image.get(x, 0)));
        push(
            &mut queue,
            &mut absorbed,
            x,
            height - 1,
            rgb(image.get(x, height - 1)),
        );
    }
    for y in 1..height - 1 {
        push(&mut queue, &mut absorbed, 0, y, rgb(image.get(0, y)));
        push(
            &mut queue,
            &mut absorbed,
            width - 1,
            y,
            rgb(image.get(width - 1, y)),
        );
    }
    while let Some((x, y, seed)) = queue.pop_front() {
        for (nx, ny) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
            push(&mut queue, &mut absorbed, nx, ny, seed);
        }
    }
    absorbed
}

fn flood_component(
    seen: &mut [bool],
    width: i32,
    height: i32,
    start_x: i32,
    start_y: i32,
) -> Option<PxRect> {
    let index = |x: i32, y: i32| (y * width + x) as usize;
    let start = index(start_x, start_y);
    if seen[start] {
        return None;
    }
    let mut pending = VecDeque::from([(start_x, start_y)]);
    seen[start] = true;
    let mut min_x = start_x;
    let mut min_y = start_y;
    let mut max_x = start_x;
    let mut max_y = start_y;
    let mut count = 0u32;
    while let Some((cx, cy)) = pending.pop_front() {
        count += 1;
        min_x = min_x.min(cx);
        min_y = min_y.min(cy);
        max_x = max_x.max(cx);
        max_y = max_y.max(cy);
        for (nx, ny) in [(cx - 1, cy), (cx + 1, cy), (cx, cy - 1), (cx, cy + 1)] {
            if nx < 0 || ny < 0 || nx >= width || ny >= height {
                continue;
            }
            let slot = index(nx, ny);
            if !seen[slot] {
                seen[slot] = true;
                pending.push_back((nx, ny));
            }
        }
    }
    let rect_w = (max_x - min_x + 1) as u32;
    let rect_h = (max_y - min_y + 1) as u32;
    (rect_w >= MIN_SIDE && rect_h >= MIN_SIDE && count * 2 >= rect_w * rect_h).then_some(PxRect {
        x: min_x,
        y: min_y,
        w: rect_w,
        h: rect_h,
    })
}

fn list_items(image: &Image) -> Vec<PxRect> {
    let width = image.width() as i32;
    let height = image.height() as i32;
    if width <= 1 || height <= 1 {
        return Vec::new();
    }
    let mut seen = absorb_background(image, width, height);
    let mut found = Vec::new();
    for y in 0..height {
        for x in 0..width {
            if let Some(rect) = flood_component(&mut seen, width, height, x, y) {
                found.push(rect);
            }
        }
    }
    cluster(found)
}

fn cluster(items: Vec<PxRect>) -> Vec<PxRect> {
    let mut groups: Vec<Vec<PxRect>> = Vec::new();
    for item in items {
        if let Some(group) = groups.iter_mut().find(|group| {
            let sample = group[0];
            near(sample.w, item.w) && near(sample.h, item.h)
        }) {
            group.push(item);
        } else {
            groups.push(vec![item]);
        }
    }
    groups.into_iter().max_by_key(Vec::len).unwrap_or_default()
}

fn near(a: u32, b: u32) -> bool {
    let big = a.max(b);
    let small = a.min(b);
    big - small <= (big / 4).max(8)
}
