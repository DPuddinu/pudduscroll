use eframe::egui;
use pudduscroll_core::AspectRatio;

use crate::ui::{Confirm, Route};

use super::{
    click, cover, empty_frames_hold_a_visible_plus, plus_names, ready, rect, settle, shown, tap,
};

#[test]
fn an_empty_carousel_frame_shows_a_plus() {
    let (ctx, mut app) = ready();
    app.new_carousel(&ctx);
    settle(&mut app, &ctx);
    let frames = app.layout().expect("layout").frames.len();
    assert_eq!(frames, 1);
    assert_eq!(plus_names(&app).len(), 1);
    empty_frames_hold_a_visible_plus(&app);
    for name in ["home", "export", "share"] {
        assert!(shown(&app, name), "{name} missing");
    }
    for name in [
        "canvas-1:1",
        "canvas-4:5",
        "canvas-3:4",
        "canvas-16:9",
        "canvas-9:16",
    ] {
        assert!(shown(&app, name), "{name} missing");
    }
    assert!(shown(&app, "rail-tool-canvas"));
    assert!(!shown(&app, "rail-tool-frame"));
    assert!(shown(&app, "add-canvas-left"));
    assert!(shown(&app, "add-canvas"));
    assert!(shown(&app, "remove-canvas"));
    let canvases = app.layout().expect("layout").canvas_count;
    click(&mut app, &ctx, "add-canvas");
    settle(&mut app, &ctx);
    assert_eq!(app.layout().expect("layout").canvas_count, canvases + 1);
    app.active_canvas = Some(0);
    settle(&mut app, &ctx);
    let preset = rect(&app, "canvas-1:1");
    let count = rect(&app, "canvas-count");
    let left = rect(&app, "add-canvas-left");
    let right = rect(&app, "add-canvas");
    let remove = rect(&app, "remove-canvas");
    assert!((preset.center().y - count.center().y).abs() < 4.0);
    assert!(left.top() - preset.bottom() < 20.0);
    assert!(count.left() > rect(&app, "canvas-9:16").right());
    let row = count.right() - left.left();
    assert!(left.width() < row * 0.7);
    assert!(right.width() < row * 0.7);
    assert!(remove.width() < row * 0.7);
    assert!((left.center().y - right.center().y).abs() < 4.0);
    assert!(right.left() > left.right());
    let row_bottom = left.bottom().max(right.bottom()).max(remove.bottom());
    let after = rect(&app, "add-frame").top() - row_bottom;
    assert!(after < 20.0, "{after}");
    for name in [
        "grid",
        "snap",
        "grid-squares",
        "add-frame",
        "edit-frame",
        "remove-frame",
        "frame-aspect-1:1",
        "frame-aspect-4:5",
        "frame-aspect-3:4",
        "frame-aspect-16:9",
        "frame-aspect-9:16",
        "rotate-frame-ccw",
        "rotate-frame-cw",
        "rotate-frame-free",
    ] {
        assert!(shown(&app, name), "{name} missing");
    }
    click(&mut app, &ctx, "rail-tool-photo");
    settle(&mut app, &ctx);
    for name in [
        "from-link",
        "rotate-ccw",
        "rotate-cw",
        "rotate-free",
        "flip-horizontal",
        "flip-vertical",
    ] {
        assert!(shown(&app, name), "{name} missing");
    }
    assert!(shown(&app, "rail-tool-snapshots"));
}

#[test]
fn a_template_frame_has_no_plus() {
    let (ctx, mut app) = ready();
    let id = app
        .library
        .create_template("Template".to_string(), AspectRatio::FOUR_FIVE, cover());
    app.library
        .templates
        .iter_mut()
        .find(|template| template.id == id)
        .expect("template")
        .layout
        .add_frame(0);
    app.enter(Route::Template(id), &ctx);
    settle(&mut app, &ctx);
    assert_eq!(app.layout().expect("layout").frames.len(), 1);
    assert_eq!(plus_names(&app), Vec::<String>::new());
    assert!(!shown(&app, "share"));
    click(&mut app, &ctx, "rail-tool-photo");
    settle(&mut app, &ctx);
    assert!(!shown(&app, "from-link"));
    assert!(!shown(&app, "rotate-ccw"));
    assert!(!shown(&app, "flip-horizontal"));
    assert!(!shown(&app, "flip-vertical"));
    click(&mut app, &ctx, "rail-tool-canvas");
    settle(&mut app, &ctx);
    assert!(shown(&app, "add-frame"));
}

#[test]
fn creating_a_template_does_not_save_a_carousel() {
    let (ctx, mut app) = ready();
    assert!(app.library.carousels.is_empty());
    app.create_name = "Blank".to_string();
    app.create_ratio = AspectRatio::FOUR_FIVE;
    app.create_template(&ctx);
    settle(&mut app, &ctx);
    assert!(matches!(app.route, Route::Template(_)));
    assert_eq!(app.library.templates.len(), 1);
    assert!(app.library.carousels.is_empty());
    app.go_home();
    settle(&mut app, &ctx);
    assert!(matches!(app.route, Route::Home));
    assert_eq!(app.library.templates.len(), 1);
    assert!(app.library.carousels.is_empty());
}

#[test]
fn settings_keep_export_format_and_bindings() {
    let (ctx, mut app) = ready();
    app.settings.format = pudduscroll_core::ExportFormat::Jpeg;
    app.settings_open = true;
    settle(&mut app, &ctx);
    for name in [
        "settings-back",
        "settings-jpeg",
        "settings-png",
        "settings-quality",
        "bind-new-carousel",
        "bind-export",
        "bind-undo",
        "bind-add-frame",
    ] {
        assert!(shown(&app, name), "{name} missing");
    }
    #[cfg(not(target_arch = "wasm32"))]
    assert!(shown(&app, "settings-choose-folder"));
    #[cfg(target_arch = "wasm32")]
    assert!(!shown(&app, "settings-choose-folder"));
}

#[test]
fn export_modal_offers_the_save_action() {
    let (ctx, mut app) = ready();
    app.new_carousel(&ctx);
    app.settings.folder = None;
    app.export_open = true;
    settle(&mut app, &ctx);
    assert!(shown(&app, "export-choose"));
    assert!(shown(&app, "export-go"));
    click(&mut app, &ctx, "export-go");
    settle(&mut app, &ctx);
    assert!(app.export_open);
    assert!(!app.exporting);
}

#[test]
fn export_preview_switches_slides_without_background_jobs() {
    let (ctx, mut app) = ready();
    app.new_carousel(&ctx);
    app.layout_mut().expect("layout").add_canvas();
    app.open_export();
    settle(&mut app, &ctx);
    assert_eq!(app.preview_index, 0);
    assert!(!app.photos_busy());
    tap(&mut app, &ctx, egui::Key::ArrowRight);
    settle(&mut app, &ctx);
    assert_eq!(app.preview_index, 1);
    assert!(!app.photos_busy());
}

#[test]
fn remove_photo_confirm_cancels_on_escape_and_accepts_on_enter() {
    let (ctx, mut app) = ready();
    let carousel_id = app.library.create_carousel();
    let frame_id = app
        .library
        .carousels
        .iter()
        .find(|carousel| carousel.id == carousel_id)
        .expect("carousel")
        .layout
        .frames[0]
        .id;
    app.library.set_photo(carousel_id, frame_id, cover());
    app.enter(Route::Carousel(carousel_id), &ctx);
    app.selected = Some(frame_id);
    settle(&mut app, &ctx);
    click(&mut app, &ctx, "rail-tool-photo");
    settle(&mut app, &ctx);

    click(&mut app, &ctx, "remove-photo");
    assert!(matches!(
        app.confirm,
        Some(Confirm::RemovePhoto(id)) if id == frame_id
    ));
    tap(&mut app, &ctx, egui::Key::Escape);
    assert!(app.confirm.is_none());
    assert!(
        app.layout()
            .and_then(|layout| layout.frame(frame_id))
            .is_some_and(|frame| frame.photo.is_some())
    );

    tap(&mut app, &ctx, egui::Key::Delete);
    assert!(matches!(
        app.confirm,
        Some(Confirm::RemovePhoto(id)) if id == frame_id
    ));
    tap(&mut app, &ctx, egui::Key::Enter);
    assert!(app.confirm.is_none());
    assert!(
        app.layout()
            .and_then(|layout| layout.frame(frame_id))
            .is_some_and(|frame| frame.photo.is_none())
    );
}
