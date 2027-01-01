use super::*;

#[test]
fn insert_canvas_opens_a_slot_beside_that_index() {
    let mut layout = Layout::new(AspectRatio::SQUARE);
    layout.set_canvas_count(3);
    let left = layout.add_frame(0);
    layout.set_frame_rect(left, 0.25, 0.2, 0.4, 0.4);
    let middle = layout.add_frame(0);
    layout.set_frame_rect(middle, 1.0, 0.2, 0.5, 0.5);
    let right = layout.add_frame(0);
    layout.set_frame_rect(right, 2.3, 0.1, 0.4, 0.6);
    let hung = layout.add_frame(0);
    layout.set_frame_rect(hung, -0.4, 0.0, 0.2, 0.3);

    assert!(layout.insert_canvas(1));
    assert_eq!(layout.canvas_count, 4);
    assert!((layout.frame(left).unwrap().x - 0.25).abs() < 1e-4);
    assert!((layout.frame(hung).unwrap().x + 0.4).abs() < 1e-4);
    assert!((layout.frame(middle).unwrap().x - 2.0).abs() < 1e-4);
    assert!((layout.frame(right).unwrap().x - 3.3).abs() < 1e-4);

    assert!(layout.insert_canvas(3));
    assert_eq!(layout.canvas_count, 5);
    assert!((layout.frame(middle).unwrap().x - 2.0).abs() < 1e-4);
    assert!((layout.frame(right).unwrap().x - 4.3).abs() < 1e-4);

    let tail = layout.frame(right).unwrap().x;
    assert!(layout.insert_canvas(99));
    assert_eq!(layout.canvas_count, 6);
    assert!((layout.frame(right).unwrap().x - tail).abs() < 1e-4);

    layout.set_canvas_count(MAX_CANVASES);
    let held = layout.frame(left).unwrap().x;
    assert!(!layout.insert_canvas(2));
    assert_eq!(layout.canvas_count, MAX_CANVASES);
    assert!((layout.frame(left).unwrap().x - held).abs() < 1e-4);
}

#[test]
fn add_frame_lands_on_the_chosen_canvas() {
    let mut layout = Layout::new(AspectRatio::SQUARE);
    layout.set_canvas_count(3);
    let id = layout.add_frame(2);
    assert!((layout.frame(id).unwrap().x - 2.0).abs() < 1e-6);
    assert!((layout.frame(id).unwrap().y).abs() < 1e-6);
    assert!((layout.frame(id).unwrap().w - 1.0).abs() < 1e-6);
    assert!((layout.frame(id).unwrap().h - 1.0).abs() < 1e-6);
    let clamped = layout.add_frame(99);
    assert!((layout.frame(clamped).unwrap().x - 2.0).abs() < 1e-6);
}

#[test]
fn add_left_shifts_frames_and_stops_at_the_limit() {
    let mut layout = Layout::new(AspectRatio::SQUARE);
    let id = layout.add_frame(0);
    assert!((layout.frame(id).unwrap().x).abs() < 1e-6);
    assert!(layout.add_canvas_left());
    assert_eq!(layout.canvas_count, 2);
    assert!((layout.frame(id).unwrap().x - 1.0).abs() < 1e-6);
    layout.set_canvas_count(MAX_CANVASES);
    let before = layout.frame(id).unwrap().x;
    assert!(!layout.add_canvas_left());
    assert_eq!(layout.canvas_count, MAX_CANVASES);
    assert!((layout.frame(id).unwrap().x - before).abs() < 1e-6);
}

#[test]
fn removing_a_canvas_deletes_frames_that_overlap_it() {
    let mut layout = Layout::new(AspectRatio::SQUARE);
    assert!(layout.add_canvas());
    let keep = layout.add_frame(0);
    let drop = layout.add_frame(0);
    layout.set_frame_rect(keep, 0.1, 0.1, 0.5, 0.5);
    layout.set_frame_rect(drop, 1.2, 0.2, 0.6, 0.4);
    let hanging = layout.add_frame(0);
    layout.set_frame_rect(hanging, 2.2, 0.0, 0.5, 0.5);
    let above = layout.add_frame(0);
    layout.set_frame_rect(above, 1.1, -0.8, 0.4, 0.5);
    let spanning = layout.add_frame(0);
    layout.set_frame_rect(spanning, 0.6, 0.1, 0.8, 0.5);
    let removed = layout.remove_canvases(&[1]).unwrap();
    assert_eq!(layout.canvas_count, 1);
    assert!(layout.frame(keep).is_some());
    assert!(layout.frame(drop).is_none());
    assert!(layout.frame(hanging).is_some());
    assert!((layout.frame(hanging).unwrap().x - 1.2).abs() < 1e-4);
    assert!(layout.frame(above).is_some());
    assert!((layout.frame(above).unwrap().x - 1.1).abs() < 1e-4);
    assert!(layout.frame(spanning).is_none());
    assert!(removed.contains(&drop));
    assert!(removed.contains(&spanning));
    assert!(!removed.contains(&keep));
    assert!(layout.remove_canvases(&[0]).is_none());
}

#[test]
fn removing_selected_canvases_closes_the_gap() {
    let mut layout = Layout::new(AspectRatio::SQUARE);
    layout.set_canvas_count(4);
    let left = layout.add_frame(0);
    layout.set_frame_rect(left, 0.2, 0.2, 0.5, 0.5);
    let middle = layout.add_frame(0);
    layout.set_frame_rect(middle, 1.2, 0.2, 0.4, 0.4);
    let right = layout.add_frame(0);
    layout.set_frame_rect(right, 2.2, 0.1, 0.5, 0.6);
    let span = layout.add_frame(0);
    layout.set_frame_rect(span, 1.6, 0.1, 0.8, 0.5);
    let removed = layout.remove_canvases(&[1, 3]).unwrap();
    assert_eq!(layout.canvas_count, 2);
    assert!((layout.frame(left).unwrap().x - 0.2).abs() < 1e-4);
    assert!(layout.frame(middle).is_none());
    assert!(layout.frame(span).is_none());
    assert!((layout.frame(right).unwrap().x - 1.2).abs() < 1e-4);
    assert!(removed.contains(&middle) && removed.contains(&span));
    assert!(!removed.contains(&left) && !removed.contains(&right));
}

#[test]
fn removing_the_first_canvas_shifts_the_rest_left() {
    let mut layout = Layout::new(AspectRatio::SQUARE);
    layout.set_canvas_count(3);
    let stay = layout.add_frame(0);
    layout.set_frame_rect(stay, 1.25, 0.0, 0.5, 1.0);
    let gone = layout.add_frame(0);
    layout.set_frame_rect(gone, 0.1, 0.1, 0.4, 0.4);
    let removed = layout.remove_canvases(&[0]).unwrap();
    assert_eq!(layout.canvas_count, 2);
    assert!(removed.contains(&gone));
    assert!((layout.frame(stay).unwrap().x - 0.25).abs() < 1e-4);
}

#[test]
fn removing_canvases_keeps_one_and_ignores_unknown_indices() {
    let mut layout = Layout::new(AspectRatio::SQUARE);
    layout.set_canvas_count(3);
    assert!(layout.remove_canvases(&[]).is_none());
    assert!(layout.remove_canvases(&[9]).is_none());
    assert!(layout.remove_canvases(&[0, 1, 2]).is_none());
    assert_eq!(layout.canvas_count, 3);
    let removed = layout.remove_canvases(&[0, 0, 9]);
    assert!(removed.is_some());
    assert_eq!(layout.canvas_count, 2);
}

#[test]
fn a_span_selects_every_canvas_it_touches() {
    assert_eq!(canvases_touched(4, 0.5, 0.2, 2.1, 0.8), vec![0, 1, 2]);
    assert_eq!(canvases_touched(4, 2.1, 0.8, 0.5, 0.2), vec![0, 1, 2]);
    assert_eq!(canvases_touched(4, 0.2, 1.2, 0.8, 1.5), Vec::<usize>::new());
    assert_eq!(canvases_touched(4, 0.2, 0.5, 1.8, 0.5), vec![0, 1]);
    assert_eq!(canvases_touched(4, 1.2, 0.1, 1.2, 0.9), vec![1]);
    assert_eq!(canvas_at(4, 1.0, 0.5), Some(1));
    assert_eq!(canvas_at(4, 4.0, 1.0), Some(3));
    assert_eq!(canvas_at(4, 4.01, 0.5), None);
    assert_eq!(canvas_at(4, -0.1, 0.5), None);
    assert_eq!(canvas_at(4, 0.5, -0.1), None);
}

#[test]
fn most_overlapping_canvas_picks_largest_overlap_and_breaks_ties() {
    let mut layout = Layout::new(AspectRatio::SQUARE);
    layout.set_canvas_count(5);
    let id = layout.add_frame(2);

    layout.set_frame_rect(id, 2.0, 0.0, 1.0, 1.0);
    assert_eq!(layout.most_overlapping_canvas(id, None), Some(2));

    // Straddling 1 and 2: more on canvas 1
    layout.set_frame_rect(id, 1.4, 0.0, 1.0, 1.0);
    assert_eq!(layout.most_overlapping_canvas(id, Some(2)), Some(1));

    // Straddling 1 and 2: more on canvas 2
    layout.set_frame_rect(id, 1.6, 0.0, 1.0, 1.0);
    assert_eq!(layout.most_overlapping_canvas(id, Some(1)), Some(2));

    // Exact 50/50 tie across 1 and 2
    layout.set_frame_rect(id, 1.5, 0.0, 1.0, 1.0);
    assert_eq!(layout.most_overlapping_canvas(id, Some(2)), Some(2));
    assert_eq!(layout.most_overlapping_canvas(id, Some(1)), Some(1));
    assert_eq!(layout.most_overlapping_canvas(id, None), Some(1));
    assert_eq!(layout.most_overlapping_canvas(id, Some(0)), Some(1));

    // Outside the strip on every side -> None
    layout.set_frame_rect(id, -1.5, 0.0, 1.0, 1.0);
    assert_eq!(layout.most_overlapping_canvas(id, Some(0)), None);
    layout.set_frame_rect(id, 5.2, 0.0, 1.0, 1.0);
    assert_eq!(layout.most_overlapping_canvas(id, Some(4)), None);
    layout.set_frame_rect(id, 1.0, -1.0, 1.0, 1.0);
    assert_eq!(layout.most_overlapping_canvas(id, Some(1)), None);
    layout.set_frame_rect(id, 1.0, 1.0, 1.0, 1.0);
    assert_eq!(layout.most_overlapping_canvas(id, Some(1)), None);

    // Partial vertical overlap still counts
    layout.set_frame_rect(id, 0.0, -0.45, 1.0, 0.7);
    assert_eq!(layout.most_overlapping_canvas(id, None), Some(0));

    // Zero-area touch on seam prefers the overlapping canvas
    layout.set_frame_rect(id, 1.0, 0.0, 1.0, 1.0);
    assert_eq!(layout.most_overlapping_canvas(id, Some(0)), Some(1));

    // Rotated frame overlapping canvases
    layout.set_ratio(AspectRatio::FOUR_FIVE);
    layout.set_frame_rect(id, 1.4, 0.1, 1.0, 0.8);
    layout.set_frame_rotation(id, 0.35);
    assert_eq!(layout.most_overlapping_canvas(id, None), Some(1));
    layout.set_frame_rect(id, 1.6, 0.1, 1.0, 0.8);
    assert_eq!(layout.most_overlapping_canvas(id, None), Some(2));
    layout.set_frame_rect(id, -2.5, 0.0, 0.8, 0.8);
    assert_eq!(layout.most_overlapping_canvas(id, Some(0)), None);

    assert_eq!(layout.most_overlapping_canvas(FrameId(999), None), None);
}
