use std::collections::VecDeque;

use crate::image::{Image, dist_sq, rgb};
use crate::scene::PxRect;

const ABSORB_SLACK: i32 = 80;
const MIN_SIDE: u32 = 64;

pub(crate) fn list_items(image: &Image) -> Vec<PxRect> {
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
