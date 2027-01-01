use eframe::egui;

use super::render::{TOAST_BOTTOM, TOAST_MARGIN, toast_inset, toast_shadow, toast_transform};
use super::{Spring, TOAST_LIFE, Toaster};

#[test]
fn the_toast_keeps_a_margin_under_the_shadow() {
    let inset = toast_inset();
    let edge = toast_shadow().margin();
    let right = inset.x - edge.right;
    let bottom = inset.y - edge.bottom;
    assert!((right - TOAST_MARGIN).abs() < f32::EPSILON);
    assert!((bottom - TOAST_BOTTOM).abs() < f32::EPSILON);
}

#[test]
fn the_toast_scales_in_place_without_sliding() {
    let pivot = egui::pos2(400.0, 300.0);
    let settled = toast_transform(pivot, 1.0);
    assert_eq!(settled, egui::emath::TSTransform::IDENTITY);
    let hidden = toast_transform(pivot, 0.0);
    assert!((hidden.scaling - 0.94).abs() < 0.001);
    let corner = hidden.mul_pos(pivot);
    assert!((corner.x - pivot.x).abs() < 0.001);
    assert!((corner.y - pivot.y).abs() < 0.001);
}

#[test]
fn the_spring_arrives_quickly_and_reverses_in_flight() {
    let mut spring = Spring::default();
    let frame = 1.0 / 60.0;
    for _ in 0..13 {
        spring.step(1.0, frame);
    }
    assert!(spring.value > 0.95, "{}", spring.value);
    assert!(spring.value < 1.02, "{}", spring.value);
    let going = spring.velocity;
    spring.step(0.0, frame);
    assert!(spring.velocity < going);
}

#[test]
fn a_newer_edit_closes_the_undo_toast() {
    let mut toaster = Toaster::default();
    toaster.push("Frame deleted".into(), Some(TOAST_LIFE), true);
    toaster.push("Choose a cover".into(), Some(TOAST_LIFE), false);
    toaster.close_undo();
    let open: Vec<_> = toaster
        .items
        .iter()
        .filter(|toast| toast.open)
        .map(|toast| toast.text.as_str())
        .collect();
    assert_eq!(open, ["Choose a cover"]);
}
