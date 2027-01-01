use eframe::egui;

use crate::ui::Route;
use crate::ui::draw::frame_screen;

use super::{cover, paint, paint_view, ready, settle, visible_canvas_hit};

#[test]
fn middle_drag_pans_the_strip_on_a_narrow_screen() {
    let (ctx, mut app) = ready();
    app.new_carousel(&ctx);
    let view = egui::vec2(390.0, 844.0);
    paint_view(&mut app, &ctx, Vec::new(), view);
    paint_view(&mut app, &ctx, Vec::new(), view);
    let from = app.view_rect.expect("view").center();
    let to = from + egui::vec2(0.0, -80.0);
    let before = app.strip_pan;
    let press = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Middle,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    paint_view(&mut app, &ctx, vec![egui::Event::PointerMoved(from)], view);
    paint_view(&mut app, &ctx, vec![press(from, true)], view);
    paint_view(&mut app, &ctx, vec![egui::Event::PointerMoved(to)], view);
    assert!(
        (app.strip_pan.y - before.y).abs() > 40.0,
        "pan {:?} -> {:?}",
        before,
        app.strip_pan
    );
}

#[test]
fn dragging_an_empty_canvas_pans_the_strip() {
    let (ctx, mut app) = ready();
    app.new_carousel(&ctx);
    let view = egui::vec2(390.0, 844.0);
    paint_view(&mut app, &ctx, Vec::new(), view);
    paint_view(&mut app, &ctx, Vec::new(), view);
    app.edit_frame = false;
    let (_, from) = visible_canvas_hit(&app);
    let to = from + egui::vec2(0.0, -80.0);
    let before = app.strip_pan;
    let press = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    paint_view(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(from), press(from, true)],
        view,
    );
    paint_view(&mut app, &ctx, vec![egui::Event::PointerMoved(to)], view);
    assert!(
        (app.strip_pan.y - before.y).abs() > 40.0,
        "pan {:?} -> {:?} gesture {} from {:?} view {:?}",
        before,
        app.strip_pan,
        app.gesture,
        from,
        app.view_rect
    );
}

#[test]
fn background_pan_keeps_moving_when_a_photo_frame_slides_under_press_origin() {
    let (ctx, mut app) = ready();
    app.new_carousel(&ctx);
    settle(&mut app, &ctx);
    let Route::Carousel(carousel_id) = app.route else {
        panic!("expected carousel route");
    };
    let id = app.layout().expect("layout").frames[0].id;
    app.library.set_photo(carousel_id, id, cover());
    app.editor_zoom = 1.5;
    app.center_strip = false;
    settle(&mut app, &ctx);

    let view = app.view_rect.expect("view");
    app.strip_pan.y = 40.0;
    settle(&mut app, &ctx);
    let strip = app.strip_rect.expect("strip");
    let from = egui::pos2(strip.center().x, strip.min.y - 12.0);
    assert!(view.contains(from));
    assert!(!strip.contains(from));

    let press = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    paint(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(from), press(from, true)],
    );
    let step1 = from + egui::vec2(0.0, -30.0);
    paint(&mut app, &ctx, vec![egui::Event::PointerMoved(step1)]);
    let after_step1 = app.strip_pan.y;
    assert!(
        (after_step1 - 10.0).abs() < 1.0,
        "step1 should pan strip up: {after_step1}"
    );

    let step2 = step1 + egui::vec2(0.0, -50.0);
    paint(&mut app, &ctx, vec![egui::Event::PointerMoved(step2)]);
    assert!(
        app.strip_rect.expect("strip").contains(from),
        "photo frame should cover press origin during step2"
    );
    assert!(
        (app.strip_pan.y - after_step1 + 50.0).abs() < 1.0,
        "pan stalled after frame covered origin: {} -> {}",
        after_step1,
        app.strip_pan.y
    );

    let back_near_origin = from + egui::vec2(0.0, -2.0);
    let before_back = app.strip_pan.y;
    paint(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(back_near_origin)],
    );
    assert!(
        (app.strip_pan.y - before_back - (back_near_origin.y - step2.y)).abs() < 1.0,
        "pan stalled when crossing back near origin"
    );

    paint(&mut app, &ctx, vec![press(back_near_origin, false)]);
}

#[test]
fn dragging_a_frame_selects_the_most_overlapping_destination_canvas() {
    let (ctx, mut app) = ready();
    app.new_carousel(&ctx);
    let id = app.layout().expect("layout").frames[0].id;
    let layout = app.layout_mut().expect("layout");
    layout.set_canvas_count(5);
    layout.set_frame_rect(id, 2.0, 0.0, 1.0, 1.0);
    app.edit_frame = true;
    app.snap_to_grid = false;
    app.selected = Some(id);
    settle(&mut app, &ctx);

    let strip = app.strip_rect.expect("strip");
    let frame_rect = frame_screen(strip, 5, app.layout().expect("layout").frame(id).unwrap());
    // Avoid the centered empty-frame '+' button
    let start = egui::pos2(
        frame_rect.left() + frame_rect.width() * 0.2,
        frame_rect.top() + frame_rect.height() * 0.2,
    );
    let canvas_w = strip.width() / 5.0;
    let dest = egui::pos2(start.x - canvas_w, start.y);

    // Press on canvas 2 (index 2)
    paint(
        &mut app,
        &ctx,
        vec![
            egui::Event::PointerMoved(start),
            egui::Event::PointerButton {
                pos: start,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    assert!(app.drag.is_some());
    assert_eq!(app.active_canvas, Some(2));

    // Drag to canvas 1 (index 1) -> active_canvas updates live
    paint(&mut app, &ctx, vec![egui::Event::PointerMoved(dest)]);
    assert_eq!(app.active_canvas, Some(1));

    // Release -> stays on canvas 1
    paint(
        &mut app,
        &ctx,
        vec![egui::Event::PointerButton {
            pos: dest,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert_eq!(app.active_canvas, Some(1));
}

#[test]
fn dragging_a_frame_from_editor_field_selects_destination_canvas() {
    let (ctx, mut app) = ready();
    app.new_carousel(&ctx);
    let id = app.layout().expect("layout").frames[0].id;
    let layout = app.layout_mut().expect("layout");
    layout.set_canvas_count(5);
    layout.set_frame_rect(id, 0.2, -0.82, 0.8, 0.8);
    app.edit_frame = true;
    app.snap_to_grid = false;
    app.selected = Some(id);
    settle(&mut app, &ctx);

    let view = app.view_rect.expect("view");
    let strip = app.strip_rect.expect("strip");
    let frame_rect = frame_screen(strip, 5, app.layout().expect("layout").frame(id).unwrap());
    // Press inside the visible editor field portion of the frame (off its centered '+')
    let start = egui::pos2(
        frame_rect.left() + frame_rect.width() * 0.2,
        frame_rect.bottom() - frame_rect.height() * 0.15,
    );
    assert!(view.contains(start));
    assert!(!strip.contains(start));
    assert!(frame_rect.contains(start));
    let canvas_w = strip.width() / 5.0;
    let dest = egui::pos2(strip.left() + canvas_w * 2.5, strip.center().y);

    // Press in editor field -> no canvas selected (not canvas 0)
    paint(
        &mut app,
        &ctx,
        vec![
            egui::Event::PointerMoved(start),
            egui::Event::PointerButton {
                pos: start,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    assert!(app.drag.is_some());
    assert_eq!(app.active_canvas, None);

    // Drag onto 3rd canvas (index 2) and release
    paint(&mut app, &ctx, vec![egui::Event::PointerMoved(dest)]);
    assert_eq!(app.active_canvas, Some(2));
    paint(
        &mut app,
        &ctx,
        vec![egui::Event::PointerButton {
            pos: dest,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert_eq!(app.active_canvas, Some(2));
}
