mod canvas_and_frames;
mod editor_tools;
mod gestures;
mod home_and_layout;
mod pixel_checks;

use eframe::App;
use eframe::egui;

use crate::ui::PudduScrollApp;
use crate::ui::draw::frame_screen;

const VIEW: egui::Vec2 = egui::vec2(1440.0, 900.0);

fn ready() -> (egui::Context, PudduScrollApp) {
    let ctx = egui::Context::default();
    let mut app = PudduScrollApp::assemble(&ctx);
    app.library_ready = true;
    app.status.clear();
    (ctx, app)
}

fn paint(app: &mut PudduScrollApp, ctx: &egui::Context, events: Vec<egui::Event>) {
    paint_view(app, ctx, events, VIEW);
}

fn paint_view(
    app: &mut PudduScrollApp,
    ctx: &egui::Context,
    events: Vec<egui::Event>,
    view: egui::Vec2,
) {
    let mut host = eframe::Frame::_new_kittest();
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, view)),
        time: Some(0.0),
        predicted_dt: 1.0 / 60.0,
        focused: true,
        events,
        ..Default::default()
    };
    let mut output = ctx.run_ui(raw, |ui| {
        app.ui(ui, &mut host);
    });
    output.textures_delta.clear();
}

fn settle(app: &mut PudduScrollApp, ctx: &egui::Context) {
    paint(app, ctx, Vec::new());
    paint(app, ctx, Vec::new());
}

fn shown(app: &PudduScrollApp, name: &str) -> bool {
    app.widgets.iter().any(|(widget, _)| widget == name)
}

fn rect(app: &PudduScrollApp, name: &str) -> egui::Rect {
    app.widgets
        .iter()
        .find(|(widget, _)| widget == name)
        .map_or(egui::Rect::NOTHING, |(_, rect)| *rect)
}

fn click(app: &mut PudduScrollApp, ctx: &egui::Context, name: &str) {
    click_at(app, ctx, rect(app, name).center());
}

fn plus_names(app: &PudduScrollApp) -> Vec<String> {
    app.widgets
        .iter()
        .filter(|(name, _)| name.starts_with("plus-"))
        .map(|(name, _)| name.clone())
        .collect()
}

fn cover() -> crate::library::Blob {
    cover_image(8, 8, [10, 20, 30, 255])
}

fn cover_image(width: u32, height: u32, pixel: [u8; 4]) -> crate::library::Blob {
    let image = image::RgbaImage::from_pixel(width, height, image::Rgba(pixel));
    let mut bytes = Vec::new();
    image::DynamicImage::ImageRgba8(image)
        .write_to(
            &mut std::io::Cursor::new(&mut bytes),
            image::ImageFormat::Png,
        )
        .expect("png");
    crate::library::blob_from_bytes("cover.png", bytes).expect("cover")
}

fn empty_frames_hold_a_visible_plus(app: &PudduScrollApp) {
    let layout = app.layout().expect("layout");
    let strip = app.strip_rect.expect("strip");
    let view = app.view_rect.expect("view");
    let count = layout.canvas_count;
    for frame in &layout.frames {
        if frame.photo.is_some() {
            continue;
        }
        let screen = frame_screen(strip, count, frame);
        let hit = rect(app, &format!("plus-{}", frame.id.0));
        assert!(
            screen.contains(hit.center()),
            "plus {} sits outside its frame",
            frame.id.0
        );
        assert!(
            view.contains(hit.center()),
            "plus {} sits outside the editor",
            frame.id.0
        );
    }
}

fn click_at(app: &mut PudduScrollApp, ctx: &egui::Context, pos: egui::Pos2) {
    click_view(app, ctx, VIEW, pos);
}

fn click_view(app: &mut PudduScrollApp, ctx: &egui::Context, view: egui::Vec2, pos: egui::Pos2) {
    let press = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    paint_view(
        app,
        ctx,
        vec![egui::Event::PointerMoved(pos), press(true)],
        view,
    );
    paint_view(app, ctx, vec![press(false)], view);
}

fn tap(app: &mut PudduScrollApp, ctx: &egui::Context, key: egui::Key) {
    paint(
        app,
        ctx,
        vec![egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
}

fn visible_canvas_hit(app: &PudduScrollApp) -> (usize, egui::Pos2) {
    let strip = app.strip_rect.expect("strip");
    let view = app.view_rect.expect("view");
    let count = app.layout().expect("layout").canvas_count;
    let canvas_w = strip.width() / count.max(1) as f32;
    let mut hit = None;
    for index in 0..count {
        let canvas = egui::Rect::from_min_size(
            egui::pos2(strip.min.x + index as f32 * canvas_w, strip.min.y),
            egui::vec2(canvas_w, strip.height()),
        );
        let visible = canvas.intersect(view);
        if visible.width() > 40.0 && visible.height() > 40.0 {
            let pos = egui::pos2(visible.min.x + 12.0, visible.min.y + 12.0);
            hit = Some((index, pos));
        }
    }
    hit.expect("visible canvas")
}

fn open_canvas_panel(app: &mut PudduScrollApp, ctx: &egui::Context, view: egui::Vec2) {
    paint_view(app, ctx, Vec::new(), view);
    paint_view(app, ctx, Vec::new(), view);
    click_view(app, ctx, view, rect(app, "rail-tool-canvas").center());
    paint_view(app, ctx, Vec::new(), view);
}

fn render_home(
    app: &mut PudduScrollApp,
    ctx: &egui::Context,
    raster: &mut pudduscroll_ui_check::Raster,
    view: egui::Vec2,
) -> pudduscroll_ui_check::Image {
    let mut host = eframe::Frame::_new_kittest();
    let mut viewports = egui::ViewportIdMap::default();
    viewports.insert(
        egui::ViewportId::ROOT,
        egui::ViewportInfo {
            native_pixels_per_point: Some(1.0),
            ..Default::default()
        },
    );
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, view)),
        viewports,
        time: Some(0.0),
        predicted_dt: 1.0 / 60.0,
        focused: true,
        ..Default::default()
    };
    let mut output = ctx.run_ui(raw, |ui| {
        app.ui(ui, &mut host);
    });
    raster.render(
        ctx,
        &mut output,
        [view.x.round() as u32, view.y.round() as u32],
    )
}
