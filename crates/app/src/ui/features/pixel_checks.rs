use eframe::egui;
use pudduscroll_core::AspectRatio;

use crate::ui::draw::frame_screen;
use crate::ui::{HomeSection, PudduScrollApp, Route};

use super::{VIEW, click, cover_image, ready, render_home};

fn expect_cards(name: &str, image: &pudduscroll_ui_check::Image) -> Result<(), String> {
    let report = pudduscroll_ui_check::standard().run(image);
    if report.ok() && report.items >= 4 {
        return Ok(());
    }
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/ui-check")
        .join(format!("{name}.png"));
    image.save_png(&path).expect("png");
    Err(format!("{name} ({} items): {report:#?}", report.items))
}

fn paint_home(
    app: &mut PudduScrollApp,
    ctx: &egui::Context,
    raster: &mut pudduscroll_ui_check::Raster,
    view: egui::Vec2,
) -> pudduscroll_ui_check::Image {
    for _ in 0..12 {
        let _ = render_home(app, ctx, raster, view);
    }
    render_home(app, ctx, raster, view)
}

#[test]
fn home_card_lists_pass_pixel_checks() {
    let (ctx, mut app) = ready();
    for (index, name) in [
        "North", "East", "South", "West", "Up", "Down", "Left", "Right",
    ]
    .into_iter()
    .enumerate()
    {
        let cover = if index % 2 == 0 {
            cover_image(64, 8, [20, 40, 90, 255])
        } else {
            cover_image(32, 32, [180, 50, 40, 255])
        };
        let id = app
            .library
            .create_template(name.to_string(), AspectRatio::FOUR_FIVE, cover);
        let template = app
            .library
            .templates
            .iter_mut()
            .find(|template| template.id == id)
            .expect("template");
        template.layout.set_canvas_count(index + 1);
    }
    for index in 0..8 {
        let id = app.library.create_carousel();
        let carousel = app
            .library
            .carousels
            .iter_mut()
            .find(|carousel| carousel.id == id)
            .expect("carousel");
        carousel.name = format!("Carousel {index}");
        carousel.layout.set_canvas_count(index + 1);
        let cover = if index % 2 == 0 {
            cover_image(64, 8, [20, 40, 90, 255])
        } else {
            cover_image(32, 32, [180, 50, 40, 255])
        };
        app.library.set_cover(id, cover);
    }
    let mut raster = pudduscroll_ui_check::Raster::default();
    let mut failures = Vec::new();
    for (name, section, view) in [
        (
            "carousels",
            HomeSection::Carousels,
            egui::vec2(1440.0, 900.0),
        ),
        (
            "templates",
            HomeSection::Templates,
            egui::vec2(1440.0, 900.0),
        ),
        (
            "carousels-narrow",
            HomeSection::Carousels,
            egui::vec2(1100.0, 720.0),
        ),
    ] {
        app.home_section = section;
        let image = paint_home(&mut app, &ctx, &mut raster, view);
        if let Err(failure) = expect_cards(name, &image) {
            failures.push(failure);
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn flip_buttons_mirror_the_photo_on_screen_and_undo() {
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
    let mut quad = image::RgbaImage::new(64, 64);
    for (x, y, px) in quad.enumerate_pixels_mut() {
        *px = match (x < 32, y < 32) {
            (true, true) => image::Rgba([220, 20, 20, 255]),
            (false, true) => image::Rgba([20, 200, 20, 255]),
            (true, false) => image::Rgba([20, 40, 220, 255]),
            (false, false) => image::Rgba([230, 220, 20, 255]),
        };
    }
    let mut bytes = Vec::new();
    image::DynamicImage::ImageRgba8(quad)
        .write_to(
            &mut std::io::Cursor::new(&mut bytes),
            image::ImageFormat::Png,
        )
        .expect("png");
    let blob = crate::library::blob_from_bytes("quad.png", bytes).expect("quad");
    app.library.set_photo(carousel_id, frame_id, blob);
    app.enter(Route::Carousel(carousel_id), &ctx);
    app.show_grid = false;
    app.selected = Some(frame_id);
    let mut raster = pudduscroll_ui_check::Raster::default();
    let _ = render_home(&mut app, &ctx, &mut raster, VIEW);
    click(&mut app, &ctx, "rail-tool-photo");
    let _ = render_home(&mut app, &ctx, &mut raster, VIEW);
    let before = render_home(&mut app, &ctx, &mut raster, VIEW);

    let strip = app.strip_rect.expect("strip");
    let frame = app
        .layout()
        .and_then(|layout| layout.frame(frame_id))
        .expect("frame")
        .clone();
    let screen = frame_screen(strip, 1, &frame);
    let sample = |img: &pudduscroll_ui_check::Image, fx: f32, fy: f32| {
        let x = (screen.left() + screen.width() * fx).round() as i32;
        let y = (screen.top() + screen.height() * fy).round() as i32;
        img.get(x, y)
    };
    let tl0 = sample(&before, 0.25, 0.25);
    let tr0 = sample(&before, 0.75, 0.25);
    let bl0 = sample(&before, 0.25, 0.75);
    let br0 = sample(&before, 0.75, 0.75);
    assert!(tl0[0] > tl0[1] && tl0[0] > tl0[2], "{tl0:?}");
    assert!(tr0[1] > tr0[0] && tr0[1] > tr0[2], "{tr0:?}");
    assert!(bl0[2] > bl0[0] && bl0[2] > bl0[1], "{bl0:?}");
    assert!(br0[0] > br0[2] && br0[1] > br0[2], "{br0:?}");

    click(&mut app, &ctx, "flip-horizontal");
    let horiz = render_home(&mut app, &ctx, &mut raster, VIEW);
    assert!(
        app.layout()
            .and_then(|layout| layout.frame(frame_id))
            .and_then(|frame| frame.photo.as_ref())
            .expect("photo")
            .flip_x
    );
    assert_eq!(sample(&horiz, 0.25, 0.25), tr0);
    assert_eq!(sample(&horiz, 0.75, 0.25), tl0);
    assert_eq!(sample(&horiz, 0.25, 0.75), br0);
    assert_eq!(sample(&horiz, 0.75, 0.75), bl0);

    click(&mut app, &ctx, "flip-vertical");
    let both = render_home(&mut app, &ctx, &mut raster, VIEW);
    let photo = app
        .layout()
        .and_then(|layout| layout.frame(frame_id))
        .and_then(|frame| frame.photo.as_ref())
        .expect("photo");
    assert!(photo.flip_x && photo.flip_y);
    assert_eq!(sample(&both, 0.25, 0.25), br0);
    assert_eq!(sample(&both, 0.75, 0.25), bl0);
    assert_eq!(sample(&both, 0.25, 0.75), tr0);
    assert_eq!(sample(&both, 0.75, 0.75), tl0);

    app.undo_edit(&ctx);
    let undone = render_home(&mut app, &ctx, &mut raster, VIEW);
    let photo = app
        .layout()
        .and_then(|layout| layout.frame(frame_id))
        .and_then(|frame| frame.photo.as_ref())
        .expect("photo");
    assert!(photo.flip_x && !photo.flip_y);
    assert_eq!(sample(&undone, 0.25, 0.25), tr0);
    assert_eq!(sample(&undone, 0.75, 0.25), tl0);
    assert_eq!(sample(&undone, 0.25, 0.75), br0);
    assert_eq!(sample(&undone, 0.75, 0.75), bl0);
}
