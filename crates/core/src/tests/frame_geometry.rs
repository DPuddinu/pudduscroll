use super::*;

#[test]
fn frame_cover_stays_inside_while_panning_and_after_a_resize() {
    let mut layout = Layout::new(AspectRatio::FOUR_FIVE);
    assert!(layout.add_canvas());
    let id = layout.add_frame(0);
    layout.set_frame_rect(id, 0.4, 0.15, 1.35, 0.62);
    layout.fill_frame(id, "night.jpg", 900, 900);
    layout.set_pan(id, -4.0, 9.0);
    let ratio = layout.ratio.value();
    let frame = layout.frame(id).unwrap();
    let photo = frame.photo.as_ref().unwrap();
    assert!((0.0..=1.0).contains(&photo.pan_x));
    assert!((0.0..=1.0).contains(&photo.pan_y));
    assert!(cover_contains_frame(frame, ratio));
    let before = frame.clone();
    let (pan_x, pan_y) = pan_for_origin(frame, ratio, frame.x - 3.0, frame.y + 3.0);
    layout.set_pan(id, pan_x, pan_y);
    let frame = layout.frame(id).unwrap();
    assert!((frame.x - before.x).abs() < 1e-6);
    assert!((frame.y - before.y).abs() < 1e-6);
    assert!((frame.w - before.w).abs() < 1e-6);
    assert!((frame.h - before.h).abs() < 1e-6);
    assert!(cover_contains_frame(frame, ratio));

    layout.set_frame_rect(id, 0.2, 0.05, 1.7, 0.84);
    let frame = layout.frame(id).unwrap();
    assert!(cover_contains_frame(frame, ratio));
    layout.set_frame_aspect(id, 1.0);
    let frame = layout.frame(id).unwrap();
    assert!(cover_contains_frame(frame, ratio));
    assert!((frame_pixel_aspect(frame.w, frame.h, ratio) - 1.0).abs() < 1e-3);
}

#[test]
fn snap_lines_the_frame_up_without_moving_the_pan() {
    let mut layout = Layout::new(AspectRatio::FOUR_FIVE);
    let id = layout.add_frame(0);
    layout.set_frame_rect(id, 0.11, 0.07, 1.2, 0.63);
    layout.fill_frame(id, "dune.png", 800, 1200);
    layout.set_pan(id, 0.25, 0.8);
    let frame = layout.frame(id).unwrap().clone();
    let (x, y) = snap_frame_to_grid(&frame);
    layout.set_frame_rect(id, x, y, frame.w, frame.h);
    let moved = layout.frame(id).unwrap();
    assert!((moved.w - frame.w).abs() < 1e-6);
    assert!((moved.h - frame.h).abs() < 1e-6);
    assert!((moved.photo.as_ref().unwrap().pan_x - 0.25).abs() < 1e-6);
    assert!((moved.photo.as_ref().unwrap().pan_y - 0.8).abs() < 1e-6);
    assert!(on_eighth(moved.x) || on_eighth(moved.x + moved.w));
    assert!(on_eighth(moved.y) || on_eighth(moved.y + moved.h));
    assert!(cover_contains_frame(moved, layout.ratio.value()));
}

#[test]
fn editor_corner_snap_keeps_the_locked_aspect() {
    let aspect = 0.42 / 0.4;
    let (x, y, w, h) =
        snap_edited_frame_resize(Handle::Se, 0.125, 0.25, 0.4, 0.42, CANVAS_GRID_STEP);
    assert!((h / w - aspect).abs() < 1e-4);
    assert!((x - 0.125).abs() < 1e-6);
    assert!((y - 0.25).abs() < 1e-6);
    assert!(on_eighth(x + w) || on_eighth(y + h));

    let (x, y, w, h) = snap_edited_frame_resize(Handle::E, 0.125, 0.11, 0.4, 0.5, CANVAS_GRID_STEP);
    assert!((x - 0.125).abs() < 1e-6);
    assert!((y - 0.11).abs() < 1e-6);
    assert!((h - 0.5).abs() < 1e-6);
    assert!(on_eighth(x + w));
}

#[test]
fn resize_snaps_only_the_edges_that_moved() {
    let (x, y, w, h) = snap_resized_frame_to_grid(Handle::E, 0.125, 0.11, 0.4, 0.5);
    assert!((x - 0.125).abs() < 1e-6);
    assert!((y - 0.11).abs() < 1e-6);
    assert!((h - 0.5).abs() < 1e-6);
    assert!((x + w - 0.5).abs() < 1e-4);
    assert!(on_eighth(x + w));

    let (x, y, w, h) = snap_resized_frame_to_grid(Handle::E, 0.0, 0.11, 0.5, 0.4);
    assert!((x - 0.0).abs() < 1e-6);
    assert!((y - 0.11).abs() < 1e-6);
    assert!((w - 0.5).abs() < 1e-6);
    assert!((h - 0.4).abs() < 1e-6);

    let (x, y, w, h) = snap_resized_frame_to_grid(Handle::W, 0.18, 0.25, 0.5, 0.5);
    assert!((x + w - 0.68).abs() < 1e-4);
    assert!((y - 0.25).abs() < 1e-6);
    assert!((h - 0.5).abs() < 1e-6);
    assert!(on_eighth(x));

    let (x, y, w, h) = snap_resized_frame_to_grid(Handle::N, 0.25, 0.18, 0.5, 0.5);
    assert!((y + h - 0.68).abs() < 1e-4);
    assert!((x - 0.25).abs() < 1e-6);
    assert!((w - 0.5).abs() < 1e-6);
    assert!(on_eighth(y));

    let (x, y, w, h) = snap_resized_frame_to_grid(Handle::S, 0.25, 0.25, 0.5, 0.42);
    assert!((y - 0.25).abs() < 1e-6);
    assert!((x - 0.25).abs() < 1e-6);
    assert!((w - 0.5).abs() < 1e-6);
    assert!(on_eighth(y + h));

    let (x, y, w, h) = snap_resized_frame_to_grid(Handle::Se, 0.125, 0.25, 0.4, 0.42);
    assert!((x - 0.125).abs() < 1e-6);
    assert!((y - 0.25).abs() < 1e-6);
    assert!(on_eighth(x + w));
    assert!(on_eighth(y + h));
    assert!((x + w - 0.5).abs() < 1e-4);
    assert!((y + h - 0.625).abs() < 1e-4);

    let mut layout = Layout::new(AspectRatio::FOUR_FIVE);
    let id = layout.add_frame(0);
    layout.set_frame_rect(id, 0.125, 0.11, 0.4, 0.5);
    layout.fill_frame(id, "night.jpg", 900, 900);
    layout.set_pan(id, 0.2, 0.7);
    let (x, y, w, h) = snap_resized_frame_to_grid(Handle::E, 0.125, 0.11, 0.4, 0.5);
    layout.set_frame_rect(id, x, y, w, h);
    let frame = layout.frame(id).unwrap();
    let photo = frame.photo.as_ref().unwrap();
    assert!((photo.pan_x - 0.2).abs() < 1e-6);
    assert!((photo.pan_y - 0.7).abs() < 1e-6);
    assert!(cover_contains_frame(frame, layout.ratio.value()));
}

#[test]
fn frame_resize_keeps_aspect_on_corners_and_changes_it_on_edges() {
    let origin = FrameRect {
        x: 0.0,
        y: 0.0,
        w: 1.0,
        h: 0.8,
    };
    let FrameRect { x, y, w, h } = resize_frame(origin, Handle::Se, 1.6, 2.2, true);
    assert!((h / w - 0.8).abs() < 1e-3);
    assert!(w > 1.2);
    let FrameRect {
        x: x2,
        y: y2,
        w: w2,
        h: h2,
    } = resize_frame(origin, Handle::E, 1.55, 0.2, false);
    assert!((y2 - 0.0).abs() < 1e-6);
    assert!((h2 - 0.8).abs() < 1e-6);
    assert!((w2 - 1.55).abs() < 1e-3);
    assert!((h2 / w2 - 0.8).abs() > 0.05);
    let _ = (x, y, x2);
}

#[test]
fn photo_stops_at_the_last_canvas_while_the_frame_continues() {
    let mut layout = Layout::new(AspectRatio::SQUARE);
    layout.set_canvas_count(2);
    let id = layout.add_frame(0);
    layout.set_frame_rect(id, 1.25, -0.2, 1.4, 1.3);
    layout.fill_frame(id, "edge", 16, 16);
    let frame = layout.frame(id).unwrap();
    assert!((frame.x + frame.w - 2.65).abs() < 1e-4);
    assert!(frame.y < 0.0);
    let visible = photo_on_canvases(frame, layout.canvas_count).unwrap();
    assert!((visible.x - 1.25).abs() < 1e-4);
    assert!(visible.y.abs() < 1e-4);
    assert!((visible.x + visible.w - 2.0).abs() < 1e-4);
    assert!((visible.y + visible.h - 1.0).abs() < 1e-4);
    let mut images = FrameImages::new();
    images.insert(id, Arc::new(solid(16, 16, [200, 30, 30, 255])));
    let canvas = render_layout(&layout, 1, &images, 40);
    assert_eq!(pixel(&canvas, 12, 20), [200, 30, 30, 255]);
    assert_eq!(pixel(&canvas, 4, 20), [255, 255, 255, 255]);
    assert_eq!(canvas.dimensions(), (40, 40));
}

#[test]
fn spanning_frame_clips_the_photo_to_each_canvas() {
    let mut layout = Layout::new(AspectRatio::SQUARE);
    layout.set_canvas_count(2);
    let id = layout.add_frame(0);
    layout.set_frame_rect(id, 0.0, 0.25, 2.0, 0.5);
    layout.fill_frame(id, "split", 40, 10);
    let mut image = RgbaImage::new(40, 10);
    for (x, _, pixel) in image.enumerate_pixels_mut() {
        *pixel = if x < 20 {
            Rgba([220, 20, 20, 255])
        } else {
            Rgba([20, 40, 220, 255])
        };
    }
    let mut images = FrameImages::new();
    images.insert(id, Arc::new(image));
    let ratio = layout.ratio.value();
    let frame = layout.frame(id).unwrap();
    assert!(cover_contains_frame(frame, ratio));
    let left = clip_frame_to_canvas(frame, 0, ratio).unwrap();
    let right = clip_frame_to_canvas(frame, 1, ratio).unwrap();
    assert!((left.dest[2] - 1.0).abs() < 1e-3);
    assert!((right.dest[2] - 1.0).abs() < 1e-3);
    assert!(clip_frame_to_canvas(frame, 0, ratio).is_some());
    let first = render_layout(&layout, 0, &images, 40);
    let second = render_layout(&layout, 1, &images, 40);
    assert_eq!(pixel(&first, 4, 2), [255, 255, 255, 255]);
    assert_eq!(pixel(&first, 8, 20), [220, 20, 20, 255]);
    assert_eq!(pixel(&first, 30, 20), [220, 20, 20, 255]);
    assert_eq!(pixel(&second, 8, 20), [20, 40, 220, 255]);
    assert_eq!(pixel(&first, 30, 36), [255, 255, 255, 255]);
}

#[test]
fn same_border_has_the_same_thickness_on_every_frame() {
    let small = bordered_frame(0.25, 0.25, 12);
    let wide = bordered_frame(1.0, 0.25, 12);
    let large = bordered_frame(1.0, 1.0, 50);
    assert_eq!(small, 10);
    assert_eq!(wide, small);
    assert_eq!(large, small);
}

fn bordered_frame(w: f32, h: f32, y: u32) -> u32 {
    let mut layout = Layout::new(AspectRatio::SQUARE);
    let id = layout.add_frame(0);
    layout.set_frame_rect(id, 0.0, 0.0, w, h);
    layout.fill_frame(id, "solid", 16, 16);
    layout.set_border(id, 0.5);
    layout.set_border_color(id, [9, 18, 27, 255]);
    let mut images = FrameImages::new();
    images.insert(id, Arc::new(solid(16, 16, [200, 30, 30, 255])));
    let image = render_layout(&layout, 0, &images, 100);
    let mut depth = 0;
    for x in 0..image.width() {
        if pixel(&image, x, y) == [9, 18, 27, 255] {
            depth += 1;
        } else {
            break;
        }
    }
    depth
}

#[test]
fn frame_border_paints_the_edge_and_keeps_the_photo() {
    let mut layout = Layout::new(AspectRatio::SQUARE);
    let id = layout.add_frame(0);
    layout.fill_frame(id, "solid", 16, 16);
    layout.set_border_color(id, [9, 18, 27, 255]);
    let mut images = FrameImages::new();
    images.insert(id, Arc::new(solid(16, 16, [200, 30, 30, 255])));
    let plain = render_layout(&layout, 0, &images, 32);
    assert_eq!(pixel(&plain, 0, 0), [200, 30, 30, 255]);
    assert_eq!(pixel(&plain, 16, 16), [200, 30, 30, 255]);
    layout.set_border(id, 4.0);
    assert!((layout.frame(id).unwrap().border - 1.0).abs() < 1e-6);
    let framed = render_layout(&layout, 0, &images, 32);
    assert_eq!(pixel(&framed, 0, 0), [9, 18, 27, 255]);
    assert_eq!(pixel(&framed, 2, 16), [9, 18, 27, 255]);
    assert_eq!(pixel(&framed, 16, 16), [200, 30, 30, 255]);
}

#[test]
fn clearing_a_photo_leaves_the_frame() {
    let mut layout = Layout::new(AspectRatio::SQUARE);
    let id = layout.add_frame(0);
    layout.fill_frame(id, "night.jpg", 32, 32);
    assert!(layout.clear_photo(id));
    let frame = layout.frame(id).unwrap();
    assert!(frame.photo.is_none());
    assert!((frame.w - 1.0).abs() < 1e-6);
    assert_eq!(layout_export_width(&layout), DEFAULT_EXPORT_WIDTH);
}

#[test]
fn carousel_copy_does_not_share_frame_photos() {
    let mut template = Layout::new(AspectRatio::FOUR_FIVE);
    template.set_canvas_count(2);
    let id = template.add_frame(0);
    template.set_frame_rect(id, 0.0, 0.0, 2.0, 1.0);
    let mut carousel = template.clone();
    carousel.fill_frame(id, "night.jpg", 900, 900);
    assert!(template.frame(id).unwrap().photo.is_none());
    assert!(carousel.frame(id).unwrap().photo.is_some());
    assert!((carousel.frame(id).unwrap().w - 2.0).abs() < 1e-6);
    let ratio = carousel.ratio.value();
    assert!(cover_contains_frame(carousel.frame(id).unwrap(), ratio));
    assert_eq!(layout_export_width(&carousel), 450);
}
