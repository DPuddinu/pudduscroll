use eframe::egui;

use super::geometry::{editor_strip_size, fit_editor_zoom, next_editor_zoom, zoom_strip_pan};
use super::outline::frame_outline_bands;

fn strip() -> egui::Rect {
    egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(300.0, 400.0))
}

#[test]
fn editor_zoom_out_has_no_floor_and_fits_wide_strips() {
    let zoomed_out = next_editor_zoom(0.25, -500.0);
    assert!(zoomed_out > 0.0 && zoomed_out < 0.05);

    let tiny = next_editor_zoom(zoomed_out, -2000.0);
    assert!(tiny > 0.0 && tiny < zoomed_out);

    let back_in = next_editor_zoom(tiny, 2000.0);
    assert!(back_in > tiny);

    // Extreme negative scroll must not underflow zoom to zero.
    let safe = next_editor_zoom(0.25, -1_000_000.0);
    assert!(safe.is_finite() && safe > 0.0);

    let bounds = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(600.0, 700.0));
    let fit = fit_editor_zoom(bounds, 1.0, 10);
    assert!(fit > 0.0 && fit < 0.25);
}

#[test]
fn zoom_strip_pan_keeps_the_pointer_on_the_same_content_when_size_matches() {
    let bounds = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(900.0, 700.0));
    let zoom = 0.7;
    let size = editor_strip_size(bounds, zoom, 0.8, 5);
    let pan = (bounds.size() - size) * 0.5;
    let pointer = egui::vec2(200.0, 300.0);
    let new_size = editor_strip_size(bounds, 1.2, 0.8, 5);
    let new_pan = zoom_strip_pan(pan, size, new_size, pointer);
    let before = (pointer - pan) / size;
    let after = (pointer - new_pan) / new_size;
    assert!((before.x - after.x).abs() < 1.0e-4);
    assert!((before.y - after.y).abs() < 1.0e-4);
    let stale = (pointer - new_pan) / size;
    assert!((stale.x - before.x).abs() > 0.05);
}

#[test]
fn zoom_strip_pan_does_not_snap_edge_when_pointer_is_outside_strip() {
    let bounds = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(900.0, 700.0));
    let size = editor_strip_size(bounds, 0.7, 0.8, 5);
    // Strip panned up above the cursor.
    let pan = egui::vec2(100.0, -200.0);
    let pointer = egui::vec2(250.0, 500.0);
    for target_zoom in [0.6, 0.8] {
        let new_size = editor_strip_size(bounds, target_zoom, 0.8, 5);
        let new_pan = zoom_strip_pan(pan, size, new_size, pointer);
        let before = (pointer - pan) / size;
        let after = (pointer - new_pan) / new_size;
        assert!((before.x - after.x).abs() < 1.0e-4);
        assert!((before.y - after.y).abs() < 1.0e-4);
        let strip_bottom = new_pan.y + new_size.y;
        assert!(strip_bottom < pointer.y);
    }
}

fn canvas(index: usize) -> egui::Rect {
    let strip = strip();
    egui::Rect::from_min_size(
        egui::pos2(strip.min.x + index as f32 * 100.0, strip.min.y),
        egui::vec2(100.0, strip.height()),
    )
}

fn covers(band: egui::Rect, canvas: egui::Rect) -> bool {
    let overlap = band.intersect(canvas);
    overlap.width() > 0.01 && overlap.height() > 0.01
}

#[test]
fn canvas_sized_frame_does_not_cover_its_canvas() {
    let strip = strip();
    let screen = canvas(0);
    for mark_edge in [false, true] {
        for band in frame_outline_bands(screen, strip, 3, mark_edge) {
            assert!(!covers(band, screen));
        }
    }
    for band in frame_outline_bands(screen, strip, 3, false) {
        assert!(!covers(band, canvas(1)));
        assert!(!covers(band, canvas(2)));
    }
}

#[test]
fn selected_canvas_edge_sits_on_the_divider() {
    let screen = canvas(0);
    let right = frame_outline_bands(screen, strip(), 3, true)[3];
    assert!(right.is_positive());
    assert!(right.left() >= screen.right() - 0.01);
    assert!((right.right() - screen.right() - 1.0).abs() < 0.01);
}

#[test]
fn inset_frame_outline_stays_on_the_frame() {
    let screen = egui::Rect::from_min_size(egui::pos2(40.0, 60.0), egui::vec2(40.0, 80.0));
    let bands = frame_outline_bands(screen, strip(), 3, false);
    assert!(bands.iter().all(egui::Rect::is_positive));
    for band in bands {
        assert!(band.left() >= screen.left() - 0.01);
        assert!(band.right() <= screen.right() + 0.01);
        assert!(band.top() >= screen.top() - 0.01);
        assert!(band.bottom() <= screen.bottom() + 0.01);
    }
}
