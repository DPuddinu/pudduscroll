use crate::{Frame, FrameId, Layout, frame_world};

const OVERLAP_ZERO_EPS: f32 = 1.0e-6;
const OVERLAP_TIE_EPS: f32 = 1.0e-5;

impl Layout {
    #[must_use]
    pub fn most_overlapping_canvas(&self, id: FrameId, preferred: Option<usize>) -> Option<usize> {
        let frame = self.frame(id)?;
        most_overlapping_canvas(frame, self.canvas_count, self.ratio.value(), preferred)
    }
}

pub(crate) fn most_overlapping_canvas(
    frame: &Frame,
    canvas_count: usize,
    ratio: f32,
    preferred: Option<usize>,
) -> Option<usize> {
    if canvas_count == 0 {
        return None;
    }
    let corners = frame_rotated_corners(frame, ratio);
    let bounds = corners.map_or(
        (frame.x, frame.y, frame.x + frame.w, frame.y + frame.h),
        bounds_of_corners,
    );
    let (start, end) = canvas_span(bounds, canvas_count)?;
    let mut best: Option<(usize, f32)> = None;
    for index in start..end {
        let x0 = index as f32;
        let x1 = x0 + 1.0;
        let area = overlap_area(corners, bounds, x0, x1);
        if area <= OVERLAP_ZERO_EPS {
            continue;
        }
        if is_better_candidate(best, index, area, preferred) {
            best = Some((index, area));
        }
    }
    best.map(|(index, _)| index)
}

fn frame_rotated_corners(frame: &Frame, ratio: f32) -> Option<[(f32, f32); 4]> {
    (frame.rotation.abs() > 1.0e-5).then(|| {
        [
            frame_world(frame, ratio, frame.x, frame.y),
            frame_world(frame, ratio, frame.x + frame.w, frame.y),
            frame_world(frame, ratio, frame.x + frame.w, frame.y + frame.h),
            frame_world(frame, ratio, frame.x, frame.y + frame.h),
        ]
    })
}

fn canvas_span(bounds: (f32, f32, f32, f32), canvas_count: usize) -> Option<(usize, usize)> {
    let (min_x, min_y, max_x, max_y) = bounds;
    let valid = min_x.is_finite()
        && min_y.is_finite()
        && max_x.is_finite()
        && max_y.is_finite()
        && max_y > 0.0
        && min_y < 1.0;
    if !valid {
        return None;
    }
    let start = (min_x.floor() as isize).max(0) as usize;
    let end = (max_x.ceil() as isize).max(0).min(canvas_count as isize) as usize;
    (start < end).then_some((start, end))
}

fn overlap_area(
    corners: Option<[(f32, f32); 4]>,
    bounds: (f32, f32, f32, f32),
    x0: f32,
    x1: f32,
) -> f32 {
    if let Some(corners) = corners {
        clipped_quad_rect_area(corners, x0, 0.0, x1, 1.0)
    } else {
        let (min_x, min_y, max_x, max_y) = bounds;
        let ox = (x1.min(max_x) - x0.max(min_x)).max(0.0);
        let oy = (1.0_f32.min(max_y) - 0.0_f32.max(min_y)).max(0.0);
        ox * oy
    }
}

fn is_better_candidate(
    best: Option<(usize, f32)>,
    index: usize,
    area: f32,
    preferred: Option<usize>,
) -> bool {
    let Some((best_index, best_area)) = best else {
        return true;
    };
    let is_preferred = preferred == Some(index);
    let best_is_preferred = preferred == Some(best_index);
    area > best_area + OVERLAP_TIE_EPS
        || (is_preferred && !best_is_preferred && area + OVERLAP_TIE_EPS >= best_area)
}

fn bounds_of_corners(corners: [(f32, f32); 4]) -> (f32, f32, f32, f32) {
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for (cx, cy) in corners {
        min_x = min_x.min(cx);
        min_y = min_y.min(cy);
        max_x = max_x.max(cx);
        max_y = max_y.max(cy);
    }
    (min_x, min_y, max_x, max_y)
}

pub(crate) fn frame_world_bounds(frame: &Frame, canvas_ratio: f32) -> (f32, f32, f32, f32) {
    frame_rotated_corners(frame, canvas_ratio).map_or(
        (frame.x, frame.y, frame.x + frame.w, frame.y + frame.h),
        bounds_of_corners,
    )
}

fn clip_poly_half_plane(
    src: &[(f32, f32); 8],
    src_len: usize,
    dst: &mut [(f32, f32); 8],
    axis_is_x: bool,
    is_min: bool,
    bound: f32,
) -> usize {
    if src_len == 0 {
        return 0;
    }
    let coord = |p: (f32, f32)| if axis_is_x { p.0 } else { p.1 };
    let inside = |p: (f32, f32)| {
        let v = coord(p);
        if is_min { v >= bound } else { v <= bound }
    };
    let intersect = |a: (f32, f32), b: (f32, f32)| {
        let va = coord(a);
        let vb = coord(b);
        let denom = vb - va;
        if denom.abs() <= 1.0e-12 {
            a
        } else {
            let t = ((bound - va) / denom).clamp(0.0, 1.0);
            (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
        }
    };
    let mut dst_len = 0;
    let mut prev = src[src_len - 1];
    let mut prev_in = inside(prev);
    for &curr in &src[..src_len] {
        let curr_in = inside(curr);
        if curr_in {
            if !prev_in && dst_len < dst.len() {
                dst[dst_len] = intersect(prev, curr);
                dst_len += 1;
            }
            if dst_len < dst.len() {
                dst[dst_len] = curr;
                dst_len += 1;
            }
        } else if prev_in && dst_len < dst.len() {
            dst[dst_len] = intersect(prev, curr);
            dst_len += 1;
        }
        prev = curr;
        prev_in = curr_in;
    }
    dst_len
}

fn clipped_quad_rect_area(corners: [(f32, f32); 4], x0: f32, y0: f32, x1: f32, y1: f32) -> f32 {
    let mut a = [(0.0_f32, 0.0_f32); 8];
    let mut b = [(0.0_f32, 0.0_f32); 8];
    a[..4].copy_from_slice(&corners);
    let len = clip_poly_half_plane(&a, 4, &mut b, true, true, x0);
    let len = clip_poly_half_plane(&b, len, &mut a, true, false, x1);
    let len = clip_poly_half_plane(&a, len, &mut b, false, true, y0);
    let len = clip_poly_half_plane(&b, len, &mut a, false, false, y1);
    if len < 3 {
        return 0.0;
    }
    let mut twice_area = 0.0_f32;
    let mut prev = a[len - 1];
    for &curr in &a[..len] {
        twice_area += prev.0 * curr.1 - curr.0 * prev.1;
        prev = curr;
    }
    (twice_area * 0.5).abs()
}

pub(crate) fn bounds_overlap(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    a.0 < b.2 && a.2 > b.0 && a.1 < b.3 && a.3 > b.1
}
