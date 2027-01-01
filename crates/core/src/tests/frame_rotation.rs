use super::*;

#[test]
fn quarter_turns_spin_the_photo_and_keep_the_frame_covered() {
    let mut layout = Layout::new(AspectRatio::SQUARE);
    let id = layout.add_frame(0);
    layout.fill_frame(id, "night.jpg", 80, 40);
    let ratio = layout.ratio.value();
    let upright = photo_local(layout.frame(id).unwrap(), ratio, 0.2, 0.4);
    assert!((upright.0 - 0.2).abs() < 1.0e-5);
    assert!((upright.1 - 0.4).abs() < 1.0e-5);
    for _ in 0..4 {
        layout.turn_photo(id, Turn::Clockwise);
        assert!(cover_contains_frame(layout.frame(id).unwrap(), ratio));
    }
    let angle = layout.frame(id).unwrap().photo.as_ref().unwrap().rotation;
    assert!(angle.abs() < 1.0e-4, "{angle}");
    layout.turn_photo(id, Turn::Counterclockwise);
    let ccw = layout.frame(id).unwrap().photo.as_ref().unwrap().rotation;
    assert!((ccw + std::f32::consts::FRAC_PI_2).abs() < 1.0e-4, "{ccw}");
    layout.set_rotation(id, f32::NAN);
    assert!((layout.frame(id).unwrap().photo.as_ref().unwrap().rotation - ccw).abs() < 1.0e-4);

    layout.set_rotation(id, std::f32::consts::FRAC_PI_4);
    let frame = layout.frame(id).unwrap();
    let (width, height) = displayed_cover(frame, ratio).unwrap();
    assert!(width > frame.w * 1.2 && height > frame.h * 1.2);
    assert!(cover_contains_frame(frame, ratio));
    let above = rotation_from_pointer(frame, ratio, 0.5, -1.0);
    assert!(above.abs() < 1.0e-4, "{above}");
    let right = rotation_from_pointer(frame, ratio, 2.0, 0.5);
    assert!(
        (right - std::f32::consts::FRAC_PI_2).abs() < 1.0e-4,
        "{right}"
    );

    let mut tall = Layout::new(AspectRatio::FOUR_FIVE);
    let tall_id = tall.add_frame(0);
    tall.fill_frame(tall_id, "night.jpg", 40, 40);
    let tall_ratio = tall.ratio.value();
    let tall_frame = tall.frame(tall_id).unwrap();
    let cx = tall_frame.x + tall_frame.w * 0.5;
    let cy = tall_frame.y + tall_frame.h * 0.5;
    let pixel_right = rotation_from_pointer(tall_frame, tall_ratio, cx + 1.0 / tall_ratio, cy);
    assert!(
        (pixel_right - std::f32::consts::FRAC_PI_2).abs() < 1.0e-4,
        "{pixel_right}"
    );
}

#[test]
fn clockwise_turn_moves_the_bottom_of_the_photo_to_the_left() {
    let mut layout = Layout::new(AspectRatio::SQUARE);
    let id = layout.add_frame(0);
    layout.fill_frame(id, "split", 64, 64);
    let mut image = RgbaImage::new(64, 64);
    for (_, y, pixel) in image.enumerate_pixels_mut() {
        *pixel = if y < 32 {
            Rgba([220, 20, 20, 255])
        } else {
            Rgba([20, 160, 40, 255])
        };
    }
    let mut images = FrameImages::new();
    images.insert(id, Arc::new(image));
    let upright = render_layout(&layout, 0, &images, 64);
    assert!(pixel(&upright, 32, 12)[0] > 180);
    assert!(pixel(&upright, 32, 52)[1] > 120);

    layout.turn_photo(id, Turn::Clockwise);
    let turned = render_layout(&layout, 0, &images, 64);
    let left = pixel(&turned, 12, 32);
    let right = pixel(&turned, 52, 32);
    assert!(left[1] > 120 && left[0] < 80, "{left:?}");
    assert!(right[0] > 180 && right[1] < 80, "{right:?}");

    layout.turn_photo(id, Turn::Counterclockwise);
    layout.turn_photo(id, Turn::Counterclockwise);
    let other = render_layout(&layout, 0, &images, 64);
    let left = pixel(&other, 12, 32);
    let right = pixel(&other, 52, 32);
    assert!(left[0] > 180 && left[1] < 80, "{left:?}");
    assert!(right[1] > 120 && right[0] < 80, "{right:?}");
}

#[test]
fn free_rotation_still_fills_the_frame() {
    let mut layout = Layout::new(AspectRatio::SQUARE);
    let id = layout.add_frame(0);
    layout.set_frame_rect(id, 0.15, 0.2, 0.7, 0.55);
    layout.fill_frame(id, "red", 48, 32);
    layout.set_rotation(id, std::f32::consts::FRAC_PI_4);
    layout.set_pan(id, 0.15, 0.85);
    let ratio = layout.ratio.value();
    assert!(cover_contains_frame(layout.frame(id).unwrap(), ratio));
    let mut images = FrameImages::new();
    images.insert(id, Arc::new(solid(48, 32, [240, 30, 30, 255])));
    let rendered = render_layout(&layout, 0, &images, 80);
    assert_eq!(pixel(&rendered, 2, 2), [255, 255, 255, 255]);
    let (width, height) = layout.ratio.export_size(80);
    let x0 = (0.15 * width as f32).ceil() as u32 + 2;
    let x1 = (0.85 * width as f32).floor() as u32 - 2;
    let y0 = (0.2 * height as f32).ceil() as u32 + 2;
    let y1 = (0.75 * height as f32).floor() as u32 - 2;
    for y in y0..y1 {
        for x in x0..x1 {
            let sample = pixel(&rendered, x, y);
            assert!(sample[0] > 200, "{x},{y} {sample:?}");
        }
    }
}

#[test]
fn quarter_turn_spins_the_frame_and_export_follows_the_quad() {
    let mut layout = Layout::new(AspectRatio::SQUARE);
    let id = layout.add_frame(0);
    layout.set_frame_rect(id, 0.1, 0.4, 0.8, 0.2);
    layout.fill_frame(id, "band", 8, 8);
    assert!(frame_at_is(&layout, 0.5, 0.5, id));
    assert!(frame_at_is(&layout, 0.2, 0.5, id));
    assert!(layout.frame_at(0.5, 0.2).is_none());
    layout.turn_frame(id, Turn::Clockwise);
    let angle = layout.frame(id).unwrap().rotation;
    assert!(
        (angle - std::f32::consts::FRAC_PI_2).abs() < 1.0e-4,
        "{angle}"
    );
    assert!(frame_at_is(&layout, 0.5, 0.2, id));
    assert!(layout.frame_at(0.2, 0.5).is_none());
    assert!(layout.frame_at(0.1, 0.4).is_none());
    layout.set_frame_rotation(id, f32::NAN);
    assert!((layout.frame(id).unwrap().rotation - angle).abs() < 1.0e-4);
    layout.turn_frame(id, Turn::Counterclockwise);
    assert!(layout.frame(id).unwrap().rotation.abs() < 1.0e-4);

    layout.turn_frame(id, Turn::Clockwise);
    let mut images = FrameImages::new();
    images.insert(id, Arc::new(solid(8, 8, [220, 30, 30, 255])));
    let turned = render_layout(&layout, 0, &images, 100);
    let flat = {
        let mut upright = layout.clone();
        upright.set_frame_rotation(id, 0.0);
        render_layout(&upright, 0, &images, 100)
    };
    let side = pixel(&flat, 20, 50);
    let above = pixel(&flat, 50, 20);
    assert!(side[0] > 180, "{side:?}");
    assert_eq!(above, [255, 255, 255, 255]);
    let spun_side = pixel(&turned, 20, 50);
    let spun_above = pixel(&turned, 50, 20);
    assert_eq!(spun_side, [255, 255, 255, 255]);
    assert!(spun_above[0] > 180, "{spun_above:?}");
}
