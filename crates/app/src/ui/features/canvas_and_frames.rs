use eframe::egui;

use crate::ui::Confirm;
use crate::ui::draw::frame_screen;

use super::{
    click, click_at, empty_frames_hold_a_visible_plus, plus_names, ready, settle, shown, tap,
    visible_canvas_hit,
};

#[test]
fn canvas_starts_inactive_and_activates_on_click() {
    let (ctx, mut app) = ready();
    app.new_carousel(&ctx);
    settle(&mut app, &ctx);
    assert_eq!(app.active_canvas, None);
    let count = app.layout().expect("layout").canvas_count;
    assert!(shown(&app, "add-canvas-left"));
    click(&mut app, &ctx, "add-canvas-left");
    settle(&mut app, &ctx);
    assert_eq!(app.layout().expect("layout").canvas_count, count + 1);
    let (index, pos) = visible_canvas_hit(&app);
    click_at(&mut app, &ctx, pos);
    settle(&mut app, &ctx);
    assert_eq!(app.active_canvas, Some(index));
    assert!(shown(&app, "add-canvas-left"));
    assert!(shown(&app, "add-canvas"));
    assert!(shown(&app, "remove-canvas"));
    let view = app.view_rect.expect("view");
    let strip = app.strip_rect.expect("strip");
    let outside = egui::pos2(view.min.x + 8.0, strip.min.y - 12.0);
    assert!(view.contains(outside));
    assert!(!strip.contains(outside));
    click_at(&mut app, &ctx, outside);
    settle(&mut app, &ctx);
    assert_eq!(app.active_canvas, None);
    assert_eq!(app.layout().expect("layout").canvas_count, count + 1);
    click(&mut app, &ctx, "add-canvas");
    settle(&mut app, &ctx);
    assert_eq!(app.layout().expect("layout").canvas_count, count + 2);
}

#[test]
fn a_frame_above_the_strip_selects_the_canvas_under_it() {
    let (ctx, mut app) = ready();
    app.new_carousel(&ctx);
    settle(&mut app, &ctx);
    let id = app.layout().expect("layout").frames[0].id;
    app.layout_mut()
        .expect("layout")
        .set_frame_rect(id, 0.0, -0.45, 1.0, 0.7);
    settle(&mut app, &ctx);
    let strip = app.strip_rect.expect("strip");
    let view = app.view_rect.expect("view");
    let screen = frame_screen(strip, 1, app.layout().expect("layout").frame(id).unwrap());
    let pos = egui::pos2(screen.center().x, strip.top() - 8.0);
    assert!(screen.contains(pos));
    assert!(view.contains(pos));
    assert!(!strip.contains(pos));
    click_at(&mut app, &ctx, pos);
    settle(&mut app, &ctx);
    assert_eq!(app.selected, Some(id));
    assert_eq!(app.active_canvas, Some(0));
}

#[test]
fn clicking_empty_editor_space_unselects_frame_and_canvas() {
    let (ctx, mut app) = ready();
    app.new_carousel(&ctx);
    settle(&mut app, &ctx);
    let id = app.layout().expect("layout").frames[0].id;
    let (_, pos) = visible_canvas_hit(&app);
    click_at(&mut app, &ctx, pos);
    settle(&mut app, &ctx);
    assert_eq!(app.selected, Some(id));
    assert_eq!(app.active_canvas, Some(0));
    app.edit_frame = true;
    app.frame_rotate = true;

    let view = app.view_rect.expect("view");
    let strip = app.strip_rect.expect("strip");
    let outside = egui::pos2(view.center().x, strip.min.y - 12.0);
    assert!(view.contains(outside));
    assert!(!strip.contains(outside));

    click_at(&mut app, &ctx, outside);
    settle(&mut app, &ctx);
    assert_eq!(app.selected, None);
    assert_eq!(app.active_canvas, None);
    assert!(!app.edit_frame);
    assert!(!app.frame_rotate);
    assert!(!app.free_rotate);
}

#[test]
fn adding_beside_keeps_the_active_canvas() {
    let (ctx, mut app) = ready();
    app.new_carousel(&ctx);
    settle(&mut app, &ctx);
    let (_, pos) = visible_canvas_hit(&app);
    click_at(&mut app, &ctx, pos);
    settle(&mut app, &ctx);
    click(&mut app, &ctx, "add-canvas");
    click(&mut app, &ctx, "add-canvas");
    settle(&mut app, &ctx);
    assert_eq!(app.layout().expect("layout").canvas_count, 3);
    app.active_canvas = Some(2);
    settle(&mut app, &ctx);
    click(&mut app, &ctx, "add-canvas-left");
    assert_eq!(app.layout().expect("layout").canvas_count, 4);
    assert_eq!(app.active_canvas, Some(3));
    app.active_canvas = Some(2);
    settle(&mut app, &ctx);
    click(&mut app, &ctx, "add-canvas");
    assert_eq!(app.layout().expect("layout").canvas_count, 5);
    assert_eq!(app.active_canvas, Some(2));
}

#[test]
fn delete_removes_the_active_canvas() {
    let (ctx, mut app) = ready();
    app.new_carousel(&ctx);
    settle(&mut app, &ctx);
    let (_, pos) = visible_canvas_hit(&app);
    click_at(&mut app, &ctx, pos);
    settle(&mut app, &ctx);
    click(&mut app, &ctx, "add-canvas");
    settle(&mut app, &ctx);
    app.active_canvas = Some(1);
    app.selected = None;
    settle(&mut app, &ctx);
    tap(&mut app, &ctx, egui::Key::Delete);
    assert!(matches!(
        &app.confirm,
        Some(Confirm::RemoveCanvases(indices)) if indices == &vec![1]
    ));
    app.confirm = None;
    let id = app.layout().expect("layout").frames[0].id;
    app.selected = Some(id);
    settle(&mut app, &ctx);
    tap(&mut app, &ctx, egui::Key::Delete);
    assert!(matches!(
        app.confirm,
        Some(Confirm::RemoveFrame(frame)) if frame == id
    ));
}

#[test]
fn add_frame_lands_on_the_active_canvas_and_undo_removes_it() {
    let (ctx, mut app) = ready();
    app.new_carousel(&ctx);
    settle(&mut app, &ctx);
    let (_, pos) = visible_canvas_hit(&app);
    click_at(&mut app, &ctx, pos);
    settle(&mut app, &ctx);
    click(&mut app, &ctx, "add-canvas");
    settle(&mut app, &ctx);
    assert_eq!(app.layout().expect("layout").canvas_count, 2);
    assert_eq!(app.active_canvas, Some(0));
    click(&mut app, &ctx, "add-frame");
    settle(&mut app, &ctx);
    let layout = app.layout().expect("layout");
    assert_eq!(layout.frames.len(), 2);
    let added = layout.frames.iter().max_by_key(|frame| frame.id.0).unwrap();
    assert!((added.x).abs() < 1e-4);
    assert_eq!(plus_names(&app).len(), 2);
    empty_frames_hold_a_visible_plus(&app);
    app.undo_edit(&ctx);
    settle(&mut app, &ctx);
    assert_eq!(app.layout().expect("layout").frames.len(), 1);
    assert_eq!(plus_names(&app).len(), 1);
}
