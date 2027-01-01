use super::*;

#[test]
fn move_frame_swaps_order_with_the_neighbor_and_keeps_each_width() {
    let mut layout = Layout::new(AspectRatio::SQUARE);
    layout.set_canvas_count(2);
    let a = layout.add_frame(0);
    let b = layout.add_frame(0);
    layout.set_frame_rect(a, 0.0, 0.2, 1.0, 0.5);
    layout.set_frame_rect(b, 1.0, 0.4, 2.0, 0.8);
    assert!(layout.adjacent_frame(a, false).is_none());
    assert!(!layout.can_move_frame(a, false));
    assert!(!layout.move_frame(a, false));
    assert!(layout.move_frame(b, false));
    let moved = layout.frame(b).unwrap();
    let other = layout.frame(a).unwrap();
    assert!((moved.x - 0.0).abs() < 1e-6);
    assert!((moved.w - 2.0).abs() < 1e-6);
    assert!((moved.y - 0.4).abs() < 1e-6);
    assert!((other.x - 2.0).abs() < 1e-6);
    assert!((other.w - 1.0).abs() < 1e-6);
    assert!((other.y - 0.2).abs() < 1e-6);

    layout.set_frame_rect(a, 0.0, 0.2, 1.0, 0.5);
    layout.set_frame_rect(b, 1.0, 0.4, 2.0, 0.8);
    assert!(layout.move_frame(a, true));
    assert!((layout.frame(b).unwrap().x - 0.0).abs() < 1e-6);
    assert!((layout.frame(b).unwrap().w - 2.0).abs() < 1e-6);
    assert!((layout.frame(a).unwrap().x - 2.0).abs() < 1e-6);
    assert!((layout.frame(a).unwrap().w - 1.0).abs() < 1e-6);

    layout.set_canvas_count(5);
    let c = layout.add_frame(0);
    layout.set_frame_rect(a, 0.0, 0.0, 1.0, 1.0);
    layout.set_frame_rect(b, 1.0, 0.0, 2.0, 1.0);
    layout.set_frame_rect(c, 4.0, 0.3, 1.0, 0.4);
    assert!(layout.move_frame(b, false));
    assert!((layout.frame(b).unwrap().x - 0.0).abs() < 1e-6);
    assert!((layout.frame(a).unwrap().x - 2.0).abs() < 1e-6);
    assert!((layout.frame(c).unwrap().x - 4.0).abs() < 1e-6);
    assert!((layout.frame(c).unwrap().y - 0.3).abs() < 1e-6);
    assert!(!layout.move_frame(b, false));
    assert!(!layout.move_frame(FrameId(99), true));
}

#[test]
fn move_frame_swaps_two_spans_instead_of_opening_a_gap() {
    let mut layout = Layout::new(AspectRatio::SQUARE);
    layout.set_canvas_count(4);
    let a = layout.add_frame(0);
    let b = layout.add_frame(2);
    layout.set_frame_rect(a, 0.0, 0.1, 2.0, 0.8);
    layout.set_frame_rect(b, 2.0, 0.2, 2.0, 0.7);
    assert!(layout.can_move_frame(a, true));
    assert!(layout.move_frame(a, true));
    let moved = layout.frame(a).unwrap();
    let other = layout.frame(b).unwrap();
    assert!((moved.x - 2.0).abs() < 1e-6);
    assert!((moved.w - 2.0).abs() < 1e-6);
    assert!((moved.y - 0.1).abs() < 1e-6);
    assert!((moved.h - 0.8).abs() < 1e-6);
    assert!((other.x - 0.0).abs() < 1e-6);
    assert!((other.w - 2.0).abs() < 1e-6);
    assert!((other.y - 0.2).abs() < 1e-6);
    assert!((other.h - 0.7).abs() < 1e-6);

    layout.set_frame_rect(a, 0.0, 0.1, 2.0, 0.8);
    layout.set_frame_rect(b, 2.0, 0.2, 1.0, 0.7);
    assert!(layout.move_frame(a, true));
    assert!((layout.frame(b).unwrap().x - 0.0).abs() < 1e-6);
    assert!((layout.frame(b).unwrap().w - 1.0).abs() < 1e-6);
    assert!((layout.frame(a).unwrap().x - 1.0).abs() < 1e-6);
    assert!((layout.frame(a).unwrap().w - 2.0).abs() < 1e-6);

    layout.set_frame_rect(a, 2.0, 0.1, 2.0, 0.8);
    layout.set_frame_rect(b, 0.0, 0.2, 2.0, 0.7);
    assert!(layout.move_frame(a, false));
    assert!((layout.frame(a).unwrap().x - 0.0).abs() < 1e-6);
    assert!((layout.frame(a).unwrap().w - 2.0).abs() < 1e-6);
    assert!((layout.frame(b).unwrap().x - 2.0).abs() < 1e-6);
    assert!((layout.frame(b).unwrap().w - 2.0).abs() < 1e-6);
}

#[test]
fn move_frame_steps_a_span_into_the_empty_canvas_past_its_edge() {
    let mut layout = Layout::new(AspectRatio::SQUARE);
    layout.set_canvas_count(5);
    let a = layout.add_frame(0);
    let b = layout.add_frame(3);
    layout.set_frame_rect(a, 0.0, 0.0, 2.0, 1.0);
    layout.set_frame_rect(b, 3.0, 0.3, 2.0, 0.4);
    assert!(layout.can_move_frame(a, true));
    assert!(layout.move_frame(a, true));
    assert!((layout.frame(a).unwrap().x - 1.0).abs() < 1e-6);
    assert!((layout.frame(a).unwrap().w - 2.0).abs() < 1e-6);
    assert!((layout.frame(b).unwrap().x - 3.0).abs() < 1e-6);
    assert!(layout.move_frame(a, true));
    assert!((layout.frame(b).unwrap().x - 1.0).abs() < 1e-6);
    assert!((layout.frame(b).unwrap().w - 2.0).abs() < 1e-6);
    assert!((layout.frame(b).unwrap().y - 0.3).abs() < 1e-6);
    assert!((layout.frame(a).unwrap().x - 3.0).abs() < 1e-6);
    assert!((layout.frame(a).unwrap().w - 2.0).abs() < 1e-6);

    layout.set_frame_rect(a, 3.0, 0.0, 2.0, 1.0);
    layout.set_frame_rect(b, 0.0, 0.3, 2.0, 0.4);
    assert!(layout.move_frame(a, false));
    assert!((layout.frame(a).unwrap().x - 2.0).abs() < 1e-6);
    assert!((layout.frame(b).unwrap().x - 0.0).abs() < 1e-6);
    assert!(layout.move_frame(a, false));
    assert!((layout.frame(a).unwrap().x - 0.0).abs() < 1e-6);
    assert!((layout.frame(b).unwrap().x - 2.0).abs() < 1e-6);
}

#[test]
fn move_frame_swaps_spans_wider_than_two_canvases() {
    let mut layout = Layout::new(AspectRatio::SQUARE);
    layout.set_canvas_count(8);
    let a = layout.add_frame(0);
    let b = layout.add_frame(5);
    layout.set_frame_rect(a, 0.0, 0.1, 5.0, 0.8);
    layout.set_frame_rect(b, 5.0, 0.2, 3.0, 0.6);
    assert!(layout.can_move_frame(a, true));
    assert!(layout.move_frame(a, true));
    let moved = layout.frame(a).unwrap();
    let other = layout.frame(b).unwrap();
    assert!((moved.x - 3.0).abs() < 1e-6);
    assert!((moved.w - 5.0).abs() < 1e-6);
    assert!((moved.y - 0.1).abs() < 1e-6);
    assert!((moved.h - 0.8).abs() < 1e-6);
    assert!((other.x - 0.0).abs() < 1e-6);
    assert!((other.w - 3.0).abs() < 1e-6);
    assert!((other.y - 0.2).abs() < 1e-6);
    assert!((other.h - 0.6).abs() < 1e-6);
    assert!(layout.move_frame(a, false));
    assert!((layout.frame(a).unwrap().x - 0.0).abs() < 1e-6);
    assert!((layout.frame(a).unwrap().w - 5.0).abs() < 1e-6);
    assert!((layout.frame(b).unwrap().x - 5.0).abs() < 1e-6);
    assert!((layout.frame(b).unwrap().w - 3.0).abs() < 1e-6);

    layout.set_frame_rect(a, 0.0, 0.1, 3.0, 0.8);
    layout.set_frame_rect(b, 4.0, 0.2, 4.0, 0.6);
    assert!(layout.move_frame(a, true));
    assert!((layout.frame(a).unwrap().x - 1.0).abs() < 1e-6);
    assert!((layout.frame(a).unwrap().w - 3.0).abs() < 1e-6);
    assert!((layout.frame(b).unwrap().x - 4.0).abs() < 1e-6);
    assert!(layout.move_frame(a, true));
    assert!((layout.frame(b).unwrap().x - 1.0).abs() < 1e-6);
    assert!((layout.frame(b).unwrap().w - 4.0).abs() < 1e-6);
    assert!((layout.frame(a).unwrap().x - 5.0).abs() < 1e-6);
    assert!((layout.frame(a).unwrap().w - 3.0).abs() < 1e-6);

    layout.set_frame_rect(a, 2.0, 0.1, 3.0, 0.8);
    layout.set_frame_rect(b, 0.0, 0.2, 1.0, 0.6);
    assert!(layout.move_frame(a, false));
    assert!((layout.frame(a).unwrap().x - 1.0).abs() < 1e-6);
    assert!((layout.frame(a).unwrap().w - 3.0).abs() < 1e-6);
    assert!((layout.frame(b).unwrap().x - 0.0).abs() < 1e-6);
    assert!(layout.move_frame(a, false));
    assert!((layout.frame(a).unwrap().x - 0.0).abs() < 1e-6);
    assert!((layout.frame(a).unwrap().w - 3.0).abs() < 1e-6);
    assert!((layout.frame(b).unwrap().x - 3.0).abs() < 1e-6);
    assert!((layout.frame(b).unwrap().w - 1.0).abs() < 1e-6);
}

#[test]
fn move_frame_steps_into_an_empty_canvas_without_swapping() {
    let mut layout = Layout::new(AspectRatio::SQUARE);
    layout.set_canvas_count(3);
    let a = layout.add_frame(0);
    let b = layout.add_frame(2);
    layout.set_frame_rect(a, 0.0, 0.1, 1.0, 0.8);
    layout.set_frame_rect(b, 2.0, 0.2, 1.0, 0.6);
    assert!(layout.can_move_frame(a, true));
    assert!(layout.move_frame(a, true));
    assert!((layout.frame(a).unwrap().x - 1.0).abs() < 1e-6);
    assert!((layout.frame(a).unwrap().w - 1.0).abs() < 1e-6);
    assert!((layout.frame(b).unwrap().x - 2.0).abs() < 1e-6);
    assert!(layout.move_frame(a, false));
    assert!((layout.frame(a).unwrap().x - 0.0).abs() < 1e-6);
    assert!(!layout.can_move_frame(a, false));
    assert!(!layout.move_frame(a, false));
    assert!(layout.move_frame(a, true));
    assert!((layout.frame(a).unwrap().x - 1.0).abs() < 1e-6);
    assert!(layout.move_frame(a, true));
    assert!((layout.frame(a).unwrap().x - 2.0).abs() < 1e-6);
    assert!((layout.frame(b).unwrap().x - 1.0).abs() < 1e-6);
}

#[test]
fn elevating_overlapping_frame_places_it_one_level_above_highest_overlap() {
    let mut layout = Layout::new(AspectRatio::FOUR_FIVE);
    layout.set_canvas_count(2);
    let b = layout.add_frame(1); // z = 0 (bottom)
    layout.set_frame_rect(b, 1.1, 0.2, 0.5, 0.5);
    let a = layout.add_frame(0); // z = 1 (middle)
    layout.set_frame_rect(a, 0.1, 0.1, 0.8, 0.8);
    let top = layout.add_frame(1); // z = 2 (top, non-overlapping with A)
    layout.set_frame_rect(top, 1.5, 0.1, 0.4, 0.4);

    // Move B so it overlaps A but not `top`.
    layout.set_frame_rect(b, 0.2, 0.2, 0.5, 0.5);
    assert!(layout.elevate_frame_over_overlapping(b));

    let order: Vec<FrameId> = layout
        .frames_front_to_back()
        .into_iter()
        .map(|frame| frame.id)
        .collect();
    // Front-to-back: top, then B (1 level above A), then A.
    assert_eq!(order, vec![top, b, a]);

    // Calling again when B is already above A makes no change.
    assert!(!layout.elevate_frame_over_overlapping(b));
}

#[test]
fn move_layer_to_front_index_reorders_cleanly() {
    let mut layout = Layout::new(AspectRatio::FOUR_FIVE);
    let f0 = layout.add_frame(0);
    layout.set_frame_rect(f0, 0.0, 0.0, 0.3, 0.3);
    let f1 = layout.add_frame(0);
    layout.set_frame_rect(f1, 0.2, 0.2, 0.3, 0.3);
    let f2 = layout.add_frame(0);
    layout.set_frame_rect(f2, 0.4, 0.4, 0.3, 0.3);

    // Front-to-back initially: [f2, f1, f0]
    assert!(layout.move_layer_to_front_index(f0, 0));
    let order: Vec<FrameId> = layout
        .frames_front_to_back()
        .into_iter()
        .map(|frame| frame.id)
        .collect();
    assert_eq!(order, vec![f0, f2, f1]);

    assert!(!layout.move_layer_to_front_index(f0, 0));
}
