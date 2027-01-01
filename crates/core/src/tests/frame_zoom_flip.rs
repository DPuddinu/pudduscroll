use super::*;

#[test]
fn wheel_zoom_scales_the_photo_around_the_pointer() {
    let mut layout = Layout::new(AspectRatio::SQUARE);
    let id = layout.add_frame(0);
    layout.fill_frame(id, "square.png", 40, 40);
    let ratio = layout.ratio.value();
    let frame = layout.frame(id).unwrap();
    assert!((frame.photo.as_ref().unwrap().zoom - 1.0).abs() < 1e-6);
    let before = cover_fit(frame, ratio).unwrap();
    let (local_x, local_y) = photo_local(frame, ratio, 0.25, 0.3);
    let u = (local_x - before.x) / before.w;
    let v = (local_y - before.y) / before.h;

    layout.zoom_photo(id, 0.25, 0.3, 2.0);
    let frame = layout.frame(id).unwrap();
    let photo = frame.photo.as_ref().unwrap();
    assert!((photo.zoom - 2.0).abs() < 1e-4);
    assert!((photo.pan_x - 0.25).abs() < 1e-3);
    assert!((photo.pan_y - 0.3).abs() < 1e-3);
    let after = cover_fit(frame, ratio).unwrap();
    assert!((after.w - before.w * 2.0).abs() < 1e-3);
    assert!((after.h - before.h * 2.0).abs() < 1e-3);
    assert!(((local_x - after.x) / after.w - u).abs() < 1e-3);
    assert!(((local_y - after.y) / after.h - v).abs() < 1e-3);
    assert!(cover_contains_frame(frame, ratio));

    let src_before = clip_frame_to_canvas(frame, 0, ratio).unwrap().src[2];
    layout.zoom_photo(id, 0.5, 0.5, 2.0);
    let frame = layout.frame(id).unwrap();
    assert!((frame.photo.as_ref().unwrap().zoom - 4.0).abs() < 1e-3);
    let src_after = clip_frame_to_canvas(frame, 0, ratio).unwrap().src[2];
    assert!((src_after * 2.0 - src_before).abs() < 1.0);
    assert!(cover_contains_frame(frame, ratio));

    layout.zoom_photo(id, 0.5, 0.5, 0.01);
    let frame = layout.frame(id).unwrap();
    assert!((frame.photo.as_ref().unwrap().zoom - 1.0).abs() < 1e-4);
    assert!(cover_contains_frame(frame, ratio));

    layout.zoom_photo(id, 0.5, 0.5, 10_000.0);
    let held = layout.frame(id).unwrap().photo.as_ref().unwrap().zoom;
    assert!((held - MAX_PHOTO_ZOOM).abs() < 1e-4);
    layout.zoom_photo(id, 0.5, 0.5, f32::NAN);
    assert!((layout.frame(id).unwrap().photo.as_ref().unwrap().zoom - held).abs() < 1e-4);
    layout.set_rotation(id, 0.4);
    layout.zoom_photo(id, 0.4, 0.6, 0.5);
    let frame = layout.frame(id).unwrap();
    let zoom = frame.photo.as_ref().unwrap().zoom;
    assert!((1.0..=MAX_PHOTO_ZOOM).contains(&zoom));
    assert!(cover_contains_frame(frame, ratio));
}

#[test]
fn zoom_in_shows_the_middle_of_the_photo_and_zoom_out_restores_it() {
    let mut layout = Layout::new(AspectRatio::SQUARE);
    let id = layout.add_frame(0);
    layout.fill_frame(id, "target", 40, 40);
    let mut image = RgbaImage::from_pixel(40, 40, Rgba([20, 160, 40, 255]));
    for y in 10..30 {
        for x in 10..30 {
            image.put_pixel(x, y, Rgba([220, 20, 20, 255]));
        }
    }
    let mut images = FrameImages::new();
    images.insert(id, Arc::new(image));
    let covered = render_layout(&layout, 0, &images, 40);
    assert!(pixel(&covered, 2, 2)[1] > 120);
    assert!(pixel(&covered, 20, 20)[0] > 180);

    layout.zoom_photo(id, 0.5, 0.5, 4.0);
    let zoomed = render_layout(&layout, 0, &images, 40);
    let corner = pixel(&zoomed, 2, 2);
    assert!(corner[0] > 180 && corner[1] < 80, "{corner:?}");
    assert!(cover_contains_frame(
        layout.frame(id).unwrap(),
        layout.ratio.value()
    ));

    layout.zoom_photo(id, 0.5, 0.5, 0.1);
    let frame = layout.frame(id).unwrap();
    assert!((frame.photo.as_ref().unwrap().zoom - 1.0).abs() < 1e-4);
    let restored = render_layout(&layout, 0, &images, 40);
    assert!(pixel(&restored, 2, 2)[1] > 120);
    assert!(pixel(&restored, 20, 20)[0] > 180);
}

#[test]
fn flipping_a_photo_mirrors_rendered_pixels_horizontally_and_vertically() {
    let mut layout = Layout::new(AspectRatio::SQUARE);
    let id = layout.add_frame(0);
    layout.fill_frame(id, "quad", 64, 64);
    let mut image = RgbaImage::new(64, 64);
    for (x, y, px) in image.enumerate_pixels_mut() {
        *px = match (x < 32, y < 32) {
            (true, true) => Rgba([220, 20, 20, 255]),
            (false, true) => Rgba([20, 200, 20, 255]),
            (true, false) => Rgba([20, 40, 220, 255]),
            (false, false) => Rgba([230, 220, 20, 255]),
        };
    }
    let mut images = FrameImages::new();
    images.insert(id, Arc::new(image));

    let base = render_layout(&layout, 0, &images, 64);
    assert_eq!(pixel(&base, 12, 12), [220, 20, 20, 255]);
    assert_eq!(pixel(&base, 52, 12), [20, 200, 20, 255]);
    assert_eq!(pixel(&base, 12, 52), [20, 40, 220, 255]);
    assert_eq!(pixel(&base, 52, 52), [230, 220, 20, 255]);

    layout.flip_photo(id, Flip::Horizontal);
    let horiz = render_layout(&layout, 0, &images, 64);
    assert_eq!(pixel(&horiz, 12, 12), [20, 200, 20, 255]);
    assert_eq!(pixel(&horiz, 52, 12), [220, 20, 20, 255]);
    assert_eq!(pixel(&horiz, 12, 52), [230, 220, 20, 255]);
    assert_eq!(pixel(&horiz, 52, 52), [20, 40, 220, 255]);

    layout.flip_photo(id, Flip::Vertical);
    let both = render_layout(&layout, 0, &images, 64);
    assert_eq!(pixel(&both, 12, 12), [230, 220, 20, 255]);
    assert_eq!(pixel(&both, 52, 12), [20, 40, 220, 255]);
    assert_eq!(pixel(&both, 12, 52), [20, 200, 20, 255]);
    assert_eq!(pixel(&both, 52, 52), [220, 20, 20, 255]);

    layout.flip_photo(id, Flip::Horizontal);
    layout.flip_photo(id, Flip::Vertical);
    let restored = render_layout(&layout, 0, &images, 64);
    assert_eq!(pixel(&restored, 12, 12), [220, 20, 20, 255]);
    assert_eq!(pixel(&restored, 52, 52), [230, 220, 20, 255]);
}

#[test]
fn flipping_a_rotated_or_panned_photo_mirrors_what_is_in_the_frame() {
    let mut layout = Layout::new(AspectRatio::SQUARE);
    layout.set_canvas_count(2);
    let id = layout.add_frame(0);
    layout.set_frame_rect(id, 0.0, 0.0, 2.0, 1.0);
    layout.fill_frame(id, "wide", 80, 40);
    let mut wide = RgbaImage::new(80, 40);
    for (x, _, px) in wide.enumerate_pixels_mut() {
        *px = if x < 40 {
            Rgba([220, 20, 20, 255])
        } else {
            Rgba([20, 40, 220, 255])
        };
    }
    let mut images = FrameImages::new();
    images.insert(id, Arc::new(wide));
    layout.flip_photo(id, Flip::Horizontal);
    let left_canvas = render_layout(&layout, 0, &images, 40);
    let right_canvas = render_layout(&layout, 1, &images, 40);
    assert_eq!(pixel(&left_canvas, 20, 20), [20, 40, 220, 255]);
    assert_eq!(pixel(&right_canvas, 20, 20), [220, 20, 20, 255]);

    let mut panned = Layout::new(AspectRatio::SQUARE);
    let pid = panned.add_frame(0);
    panned.fill_frame(pid, "pan", 80, 40);
    panned.set_pan(pid, 0.0, 0.5);
    let mut bands = RgbaImage::new(80, 40);
    for (x, _, px) in bands.enumerate_pixels_mut() {
        *px = if x < 20 {
            Rgba([220, 20, 20, 255])
        } else if x < 40 {
            Rgba([20, 200, 20, 255])
        } else {
            Rgba([20, 40, 220, 255])
        };
    }
    let mut pan_images = FrameImages::new();
    pan_images.insert(pid, Arc::new(bands));
    let before = render_layout(&panned, 0, &pan_images, 40);
    assert_eq!(pixel(&before, 8, 20), [220, 20, 20, 255]);
    assert_eq!(pixel(&before, 32, 20), [20, 200, 20, 255]);
    panned.flip_photo(pid, Flip::Horizontal);
    let after = render_layout(&panned, 0, &pan_images, 40);
    assert_eq!(pixel(&after, 8, 20), [20, 200, 20, 255]);
    assert_eq!(pixel(&after, 32, 20), [220, 20, 20, 255]);

    let mut rotated = Layout::new(AspectRatio::SQUARE);
    let rid = rotated.add_frame(0);
    rotated.fill_frame(rid, "rot", 64, 64);
    let mut quad = RgbaImage::new(64, 64);
    for (x, y, px) in quad.enumerate_pixels_mut() {
        *px = match (x < 32, y < 32) {
            (true, true) => Rgba([220, 20, 20, 255]),
            (false, true) => Rgba([20, 200, 20, 255]),
            (true, false) => Rgba([20, 40, 220, 255]),
            (false, false) => Rgba([230, 220, 20, 255]),
        };
    }
    let mut rot_images = FrameImages::new();
    rot_images.insert(rid, Arc::new(quad));
    rotated.turn_photo(rid, Turn::Clockwise);
    let turned = render_layout(&rotated, 0, &rot_images, 64);
    rotated.flip_photo(rid, Flip::Horizontal);
    let turned_h = render_layout(&rotated, 0, &rot_images, 64);
    assert_eq!(pixel(&turned_h, 12, 12), pixel(&turned, 51, 12));
    assert_eq!(pixel(&turned_h, 51, 12), pixel(&turned, 12, 12));
    assert_eq!(pixel(&turned_h, 12, 51), pixel(&turned, 51, 51));
    assert_eq!(pixel(&turned_h, 51, 51), pixel(&turned, 12, 51));

    rotated.flip_photo(rid, Flip::Vertical);
    let turned_hv = render_layout(&rotated, 0, &rot_images, 64);
    assert_eq!(pixel(&turned_hv, 12, 12), pixel(&turned_h, 12, 51));
    assert_eq!(pixel(&turned_hv, 51, 51), pixel(&turned_h, 51, 12));
}
