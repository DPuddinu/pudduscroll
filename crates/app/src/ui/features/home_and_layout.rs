use eframe::egui;
use pudduscroll_core::AspectRatio;

use crate::ui::{HomeSection, Route};

use super::{
    click, click_view, cover, open_canvas_panel, paint_view, plus_names, ready, rect, settle,
    shown, visible_canvas_hit,
};

#[test]
fn template_cards_share_a_row() {
    let (ctx, mut app) = ready();
    let mut ids = Vec::new();
    for name in ["One", "Two", "Three", "Four"] {
        ids.push(
            app.library
                .create_template(name.to_string(), AspectRatio::FOUR_FIVE, cover()),
        );
    }
    app.home_section = HomeSection::Templates;
    settle(&mut app, &ctx);
    let cards: Vec<egui::Rect> = ids
        .iter()
        .map(|id| rect(&app, &format!("template-card-{id}")))
        .collect();
    let top = cards[0].top();
    let height = cards[0].height();
    let stride = cards[1].left() - cards[0].left();
    for (index, card) in cards.iter().enumerate() {
        assert!((card.top() - top).abs() < 0.5, "card {index} top");
        assert!((card.height() - height).abs() < 0.5, "card {index} height");
        if index > 0 {
            let gap = card.left() - cards[index - 1].left();
            assert!((gap - stride).abs() < 0.5, "card {index} stride");
        }
    }
}

#[test]
fn home_offers_a_template_and_an_import() {
    let (ctx, mut app) = ready();
    settle(&mut app, &ctx);
    assert!(shown(&app, "nav-carousels"));
    assert!(shown(&app, "nav-templates"));
    assert!(shown(&app, "import-carousel"));
    assert!(shown(&app, "new-carousel"));
    let gap = rect(&app, "new-carousel").left() - rect(&app, "import-carousel").right();
    assert!(gap >= 8.0, "{gap}");
    assert!(shown(&app, "browse-templates"));
    assert!(!shown(&app, "new-template"));
    click(&mut app, &ctx, "nav-templates");
    settle(&mut app, &ctx);
    assert!(shown(&app, "new-template"));
    assert!(!shown(&app, "import-carousel"));
    assert!(!shown(&app, "new-carousel"));
    assert_eq!(plus_names(&app), Vec::<String>::new());
    assert!(!shown(&app, "share"));
}

#[test]
fn new_carousel_starts_from_one_canvas() {
    let (ctx, mut app) = ready();
    settle(&mut app, &ctx);
    click(&mut app, &ctx, "new-carousel");
    settle(&mut app, &ctx);
    assert!(matches!(app.route, Route::Carousel(_)));
    assert_eq!(app.library.carousels.len(), 1);
    assert_eq!(app.layout().expect("layout").canvas_count, 1);
    assert_eq!(app.layout().expect("layout").frames.len(), 1);
}

#[test]
fn shell_stays_visible_on_a_short_narrow_screen() {
    let (ctx, mut app) = ready();
    let view = egui::vec2(800.0, 520.0);
    paint_view(&mut app, &ctx, Vec::new(), view);
    assert!(shown(&app, "nav-carousels"));
    assert!(shown(&app, "new-carousel"));
    app.new_carousel(&ctx);
    paint_view(&mut app, &ctx, Vec::new(), view);
    assert!(shown(&app, "home"));
    assert!(shown(&app, "export"));
}

#[test]
fn narrow_editor_keeps_the_strip_beside_an_icon_rail() {
    let (ctx, mut app) = ready();
    app.new_carousel(&ctx);
    paint_view(&mut app, &ctx, Vec::new(), egui::vec2(900.0, 720.0));
    let editor = rect(&app, "editor");
    assert!(editor.width() > 800.0, "{}", editor.width());
    let canvas = rect(&app, "rail-tool-canvas");
    assert!(canvas.left() > editor.right() - 8.0);
    paint_view(&mut app, &ctx, Vec::new(), egui::vec2(1440.0, 900.0));
    let wide = rect(&app, "editor");
    assert!(wide.width() < 1200.0, "{}", wide.width());
    assert!(wide.width() > 1000.0, "{}", wide.width());
    paint_view(&mut app, &ctx, Vec::new(), egui::vec2(390.0, 844.0));
    let view = app.view_rect.expect("view");
    let strip = app.strip_rect.expect("strip");
    assert!(view.intersects(strip));
}

#[test]
fn home_nav_stacks_on_a_narrow_screen() {
    let (ctx, mut app) = ready();
    paint_view(&mut app, &ctx, Vec::new(), egui::vec2(700.0, 800.0));
    let carousels = rect(&app, "nav-carousels");
    let templates = rect(&app, "nav-templates");
    assert!((carousels.top() - templates.top()).abs() < 1.0);
    assert!(templates.left() > carousels.right());
}

#[test]
fn a_phone_tap_adds_a_canvas_on_either_side() {
    let (ctx, mut app) = ready();
    app.new_carousel(&ctx);
    let view = egui::vec2(390.0, 844.0);
    paint_view(&mut app, &ctx, Vec::new(), view);
    paint_view(&mut app, &ctx, Vec::new(), view);
    let (_, pos) = visible_canvas_hit(&app);
    click_view(&mut app, &ctx, view, pos);
    open_canvas_panel(&mut app, &ctx, view);
    let left = rect(&app, "add-canvas-left");
    let right = rect(&app, "add-canvas");
    assert!(left.height() >= 18.0, "{left:?}");
    assert!(right.height() >= 18.0, "{right:?}");
    click_view(&mut app, &ctx, view, right.center());
    assert_eq!(app.layout().expect("layout").canvas_count, 2);
    let left_again = rect(&app, "add-canvas-left");
    click_view(&mut app, &ctx, view, left_again.center());
    assert_eq!(app.layout().expect("layout").canvas_count, 3);
}

#[test]
fn a_rotated_phone_keeps_the_canvas_options_readable() {
    let (ctx, mut app) = ready();
    app.new_carousel(&ctx);
    let view = egui::vec2(844.0, 390.0);
    open_canvas_panel(&mut app, &ctx, view);
    app.active_canvas = Some(0);
    paint_view(&mut app, &ctx, Vec::new(), view);
    let left = rect(&app, "add-canvas-left");
    let right = rect(&app, "add-canvas");
    assert!(
        left.top() < 260.0 && left.bottom() < view.y - 36.0,
        "canvas actions are crushed: {left:?}"
    );
    assert!((left.center().y - right.center().y).abs() < 4.0 || right.top() > left.bottom());
    assert!(left.height() >= 18.0 && right.height() >= 18.0);
    let body = rect(&app, "rail-tool-body");
    assert!(body.height() >= 160.0, "tool pane {body:?}");
    click_view(&mut app, &ctx, view, right.center());
    assert_eq!(app.layout().expect("layout").canvas_count, 2);
}
