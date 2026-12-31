use eframe::egui;

use super::{
    ACCENT, COVER_EMPTY, EXTREME, HAIRLINE, MUTED, PANEL, RAIL_PANES, RAIL_SPLIT, SELECT_BG, TEXT,
};

pub(super) fn short_name(name: &str) -> String {
    let mut out = String::new();
    for (index, ch) in name.chars().enumerate() {
        if index == 28 {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}

#[derive(Clone, Copy)]
#[expect(dead_code, reason = "layer directional glyphs kept in icon set")]
pub(super) enum Glyph {
    Left,
    Right,
    Up,
    Down,
    Top,
    Bottom,
    RotateCcw,
    RotateCw,
    RotateFree,
    FlipHorizontal,
    FlipVertical,
    Bin,
    ToolFrame,
    ToolPhoto,
    ToolCrop,
    ToolSnapshot,
}

pub(super) fn icon_button(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    salt: impl std::hash::Hash + std::fmt::Debug,
    enabled: bool,
    selected: bool,
    glyph: Glyph,
) -> egui::Response {
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt(salt).max_rect(rect).layout(
        egui::Layout::centered_and_justified(egui::Direction::TopDown),
    ));
    child.set_clip_rect(rect.expand(1.0).intersect(child.clip_rect()));
    child.spacing_mut().button_padding = egui::vec2(0.0, 0.0);
    let icon = egui::Atom::paint(rect.size() * 0.56, move |ui, args| {
        paint_glyph(
            ui.painter(),
            args.rect,
            glyph,
            icon_ink(args.fallback_text_color),
        );
    });
    child.add_enabled(
        enabled,
        egui::Button::new(icon)
            .selected(selected)
            .min_size(rect.size())
            .corner_radius(egui::CornerRadius::same(6)),
    )
}

pub(super) fn icon_ink(color: egui::Color32) -> egui::Color32 {
    let on_accent = color.r() > 200
        && color.g() > 120
        && color.g() < 210
        && color.b() < 140
        && color.r() > color.b();
    if on_accent {
        egui::Color32::BLACK
    } else {
        color
    }
}

pub(super) fn paint_glyph(
    painter: &egui::Painter,
    rect: egui::Rect,
    glyph: Glyph,
    color: egui::Color32,
) {
    let width = (rect.width().min(rect.height()) * 0.14).clamp(1.4, 2.15);
    let stroke = egui::Stroke::new(width, color);
    match glyph {
        Glyph::Left => chevron(painter, rect, std::f32::consts::PI, stroke),
        Glyph::Right => chevron(painter, rect, 0.0, stroke),
        Glyph::Up => chevron(painter, rect, -std::f32::consts::FRAC_PI_2, stroke),
        Glyph::Down => chevron(painter, rect, std::f32::consts::FRAC_PI_2, stroke),
        Glyph::Top => capped(painter, rect, -std::f32::consts::FRAC_PI_2, stroke),
        Glyph::Bottom => capped(painter, rect, std::f32::consts::FRAC_PI_2, stroke),
        Glyph::RotateCcw => circular_arrow(painter, rect, false, stroke),
        Glyph::RotateCw => circular_arrow(painter, rect, true, stroke),
        Glyph::RotateFree => free_rotate(painter, rect, stroke),
        Glyph::FlipHorizontal => paint_flip(painter, rect, true, stroke),
        Glyph::FlipVertical => paint_flip(painter, rect, false, stroke),
        Glyph::Bin => paint_bin(painter, rect, stroke),
        Glyph::ToolFrame => paint_tool_frame(painter, rect, stroke),
        Glyph::ToolPhoto => paint_tool_photo(painter, rect, stroke),
        Glyph::ToolCrop => paint_tool_crop(painter, rect, stroke),
        Glyph::ToolSnapshot => paint_tool_snapshot(painter, rect, stroke),
    }
}

fn paint_tool_frame(painter: &egui::Painter, rect: egui::Rect, stroke: egui::Stroke) {
    let outer = rect.shrink(rect.width() * 0.08);
    let inner = rect.shrink(rect.width() * 0.28);
    painter.rect_stroke(outer, 1.0, stroke, egui::StrokeKind::Outside);
    painter.rect_stroke(inner, 1.0, stroke, egui::StrokeKind::Outside);
}

fn paint_tool_photo(painter: &egui::Painter, rect: egui::Rect, stroke: egui::Stroke) {
    let frame = rect.shrink(rect.width() * 0.1);
    painter.rect_stroke(frame, 1.5, stroke, egui::StrokeKind::Outside);
    let w = frame.width();
    let h = frame.height();
    let sun = egui::pos2(frame.left() + w * 0.72, frame.top() + h * 0.28);
    painter.circle_stroke(sun, w * 0.11, stroke);
    let ground = frame.bottom() - h * 0.18;
    let mountain = [
        egui::pos2(frame.left() + w * 0.08, ground),
        egui::pos2(frame.left() + w * 0.32, frame.top() + h * 0.42),
        egui::pos2(frame.left() + w * 0.48, frame.top() + h * 0.58),
        egui::pos2(frame.left() + w * 0.7, frame.top() + h * 0.36),
        egui::pos2(frame.right() - w * 0.08, ground),
    ];
    for pair in mountain.windows(2) {
        painter.line_segment([pair[0], pair[1]], stroke);
    }
}

pub(super) fn rail_splitter(ui: &mut egui::Ui) -> (Option<f32>, bool) {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), RAIL_SPLIT),
        egui::Sense::drag(),
    );
    let hot = response.hovered() || response.dragged();
    if hot {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
    }
    let color = if hot {
        egui::Color32::from_rgb(120, 110, 98)
    } else {
        HAIRLINE
    };
    ui.painter().hline(
        rect.x_range(),
        rect.center().y,
        egui::Stroke::new(1.0, color),
    );
    (
        response.dragged().then_some(response.drag_delta().y),
        response.drag_stopped(),
    )
}

pub(super) fn apply_rail_drag(
    mut heights: [f32; RAIL_PANES],
    index: usize,
    delta: f32,
    mins: [f32; RAIL_PANES],
) -> [f32; RAIL_PANES] {
    if index + 1 >= RAIL_PANES {
        return heights;
    }
    let pair = heights[index] + heights[index + 1];
    let min_a = mins[index];
    let min_b = mins[index + 1];
    if pair < min_a + min_b {
        return heights;
    }
    let grown = (heights[index] + delta).clamp(min_a, pair - min_b);
    heights[index] = grown;
    heights[index + 1] = pair - grown;
    heights
}

pub(super) fn rail_pane_heights(
    total: f32,
    weights: [f32; RAIL_PANES],
    mins: [f32; RAIL_PANES],
) -> [f32; RAIL_PANES] {
    let room = (total - RAIL_SPLIT * (RAIL_PANES - 1) as f32).max(0.0);
    let min_sum: f32 = mins.iter().sum();
    if room <= min_sum {
        if min_sum <= 0.0 {
            return [0.0; RAIL_PANES];
        }
        let scale = room / min_sum;
        return std::array::from_fn(|i| mins[i] * scale);
    }
    let mut heights = std::array::from_fn(|i| (room * weights[i]).max(mins[i]));
    let used: f32 = heights.iter().sum();
    if used > room {
        let mut overflow = used - room;
        for index in 0..RAIL_PANES {
            let spare = (heights[index] - mins[index]).max(0.0);
            let take = spare.min(overflow);
            heights[index] -= take;
            overflow -= take;
            if overflow <= 0.0 {
                break;
            }
        }
    } else if used < room {
        heights[RAIL_PANES - 1] += room - used;
    }
    heights
}

pub(super) fn rail_weights_from(heights: [f32; RAIL_PANES]) -> [f32; RAIL_PANES] {
    let sum: f32 = heights.iter().sum();
    if sum <= 0.0 {
        return super::DEFAULT_RAIL_WEIGHTS;
    }
    std::array::from_fn(|i| heights[i] / sum)
}

fn paint_tool_crop(painter: &egui::Painter, rect: egui::Rect, stroke: egui::Stroke) {
    let inset = rect.width() * 0.18;
    let a = rect.shrink(inset);
    painter.line_segment(
        [
            egui::pos2(a.left(), a.top()),
            egui::pos2(a.left() + inset, a.top()),
        ],
        stroke,
    );
    painter.line_segment(
        [
            egui::pos2(a.left(), a.top()),
            egui::pos2(a.left(), a.top() + inset),
        ],
        stroke,
    );
    painter.line_segment(
        [
            egui::pos2(a.right(), a.bottom()),
            egui::pos2(a.right() - inset, a.bottom()),
        ],
        stroke,
    );
    painter.line_segment(
        [
            egui::pos2(a.right(), a.bottom()),
            egui::pos2(a.right(), a.bottom() - inset),
        ],
        stroke,
    );
}

fn paint_tool_snapshot(painter: &egui::Painter, rect: egui::Rect, stroke: egui::Stroke) {
    let back = rect.shrink2(egui::vec2(rect.width() * 0.22, rect.height() * 0.28));
    let front = back.translate(egui::vec2(rect.width() * 0.1, rect.height() * 0.12));
    painter.rect_stroke(back, 1.0, stroke, egui::StrokeKind::Outside);
    painter.rect_stroke(front, 1.0, stroke, egui::StrokeKind::Outside);
}

fn paint_bin(painter: &egui::Painter, rect: egui::Rect, stroke: egui::Stroke) {
    let center = rect.center();
    let span = rect.width().min(rect.height());
    let lid = center.y - span * 0.22;
    painter.line_segment(
        [
            egui::pos2(center.x - span * 0.36, lid),
            egui::pos2(center.x + span * 0.36, lid),
        ],
        stroke,
    );
    let handle = lid - span * 0.14;
    painter.line(
        vec![
            egui::pos2(center.x - span * 0.12, lid),
            egui::pos2(center.x - span * 0.12, handle),
            egui::pos2(center.x + span * 0.12, handle),
            egui::pos2(center.x + span * 0.12, lid),
        ],
        stroke,
    );
    let top = lid + span * 0.08;
    let bottom = center.y + span * 0.38;
    painter.line(
        vec![
            egui::pos2(center.x - span * 0.28, top),
            egui::pos2(center.x + span * 0.28, top),
            egui::pos2(center.x + span * 0.2, bottom),
            egui::pos2(center.x - span * 0.2, bottom),
            egui::pos2(center.x - span * 0.28, top),
        ],
        stroke,
    );
}

pub(super) fn section_scroll(ui: &mut egui::Ui, salt: &str) -> egui::ScrollArea {
    let mut scroll = egui::style::ScrollStyle::solid();
    scroll.bar_width = 8.0;
    scroll.bar_inner_margin = 0.0;
    scroll.bar_outer_margin = 0.0;
    ui.spacing_mut().scroll = scroll;
    egui::ScrollArea::vertical()
        .id_salt(salt)
        .auto_shrink([false, true])
        .content_margin(0.0)
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
}

fn circular_arrow(
    painter: &egui::Painter,
    rect: egui::Rect,
    clockwise: bool,
    stroke: egui::Stroke,
) {
    let center = rect.center();
    let radius = rect.width().min(rect.height()) * 0.3;
    let end = -std::f32::consts::FRAC_PI_2;
    let sweep = if clockwise {
        std::f32::consts::PI * 1.45
    } else {
        -std::f32::consts::PI * 1.45
    };
    let arc_end = end - sweep.signum() * 0.42;
    let start = end - sweep;
    let steps = 16;
    let points: Vec<egui::Pos2> = (0..=steps)
        .map(|step| {
            let t = start + (arc_end - start) * (step as f32 / steps as f32);
            center + egui::vec2(t.cos(), t.sin()) * radius
        })
        .collect();
    painter.line(points, stroke);
    let tangent = if clockwise {
        end + std::f32::consts::FRAC_PI_2
    } else {
        end - std::f32::consts::FRAC_PI_2
    };
    let reach = radius * 0.62;
    let (sin, cos) = tangent.sin_cos();
    let forward = egui::vec2(cos, sin);
    let tip = center + egui::vec2(end.cos(), end.sin()) * radius + forward * reach * 0.15;
    chevron_at(painter, tip - forward * reach, tangent, reach, stroke);
}

fn free_rotate(painter: &egui::Painter, rect: egui::Rect, stroke: egui::Stroke) {
    let span = rect.width().min(rect.height());
    let radius = span * 0.24;
    let center = rect.center() + egui::vec2(0.0, radius * 0.28);
    painter.circle_stroke(center, radius, stroke);
    let edge = center - egui::vec2(0.0, radius);
    let knob = edge - egui::vec2(0.0, radius * 0.7);
    painter.line_segment([edge, knob], stroke);
    painter.circle_filled(knob, stroke.width * 1.05, stroke.color);
}

fn paint_flip(painter: &egui::Painter, rect: egui::Rect, horizontal: bool, stroke: egui::Stroke) {
    let center = rect.center();
    let span = rect.width().min(rect.height());
    let point = |along: f32, across: f32| {
        if horizontal {
            center + egui::vec2(across, along) * span
        } else {
            center + egui::vec2(along, across) * span
        }
    };
    for (start, end) in [(-0.44, -0.22), (-0.1, 0.1), (0.22, 0.44)] {
        painter.line_segment([point(start, 0.0), point(end, 0.0)], stroke);
    }
    let filled = vec![point(-0.3, -0.14), point(0.3, -0.14), point(0.3, -0.44)];
    painter.add(egui::Shape::convex_polygon(
        filled,
        stroke.color,
        egui::Stroke::NONE,
    ));
    let outline = vec![
        point(-0.3, 0.14),
        point(0.3, 0.14),
        point(0.3, 0.44),
        point(-0.3, 0.14),
    ];
    painter.line(outline, stroke);
}

pub(super) fn chevron(painter: &egui::Painter, rect: egui::Rect, angle: f32, stroke: egui::Stroke) {
    let reach = rect.width().min(rect.height()) * 0.34;
    chevron_at(painter, rect.center(), angle, reach, stroke);
}

pub(super) fn chevron_at(
    painter: &egui::Painter,
    center: egui::Pos2,
    angle: f32,
    reach: f32,
    stroke: egui::Stroke,
) {
    let (sin, cos) = angle.sin_cos();
    let point = |x: f32, y: f32| center + egui::vec2(x * cos - y * sin, x * sin + y * cos) * reach;
    painter.line(
        vec![point(-0.65, -1.0), point(1.0, 0.0), point(-0.65, 1.0)],
        stroke,
    );
}

pub(super) fn capped(painter: &egui::Painter, rect: egui::Rect, angle: f32, stroke: egui::Stroke) {
    let along = egui::vec2(angle.cos(), angle.sin());
    let side = egui::vec2(-along.y, along.x);
    let half = rect.width().min(rect.height()) * 0.42;
    let bar_center = rect.center() + along * half * 0.72;
    let bar_half = side * half * 0.85;
    painter.line(vec![bar_center - bar_half, bar_center + bar_half], stroke);
    let reach = rect.width().min(rect.height()) * 0.24;
    chevron_at(
        painter,
        rect.center() - along * reach * 0.35,
        angle,
        reach,
        stroke,
    );
}

pub(super) fn apply_style(ctx: &egui::Context) {
    let square = egui::CornerRadius::ZERO;
    let hairline = egui::Stroke::new(1.0, HAIRLINE);
    let mut visuals = egui::Visuals::dark();
    visuals.dark_mode = true;
    visuals.override_text_color = None;
    visuals.weak_text_color = Some(MUTED);
    visuals.hyperlink_color = ACCENT;
    visuals.warn_fg_color = ACCENT;
    visuals.panel_fill = PANEL;
    visuals.window_fill = PANEL;
    visuals.window_stroke = hairline;
    visuals.window_corner_radius = egui::CornerRadius::same(8);
    visuals.window_shadow = egui::Shadow::NONE;
    visuals.popup_shadow = egui::Shadow::NONE;
    visuals.menu_corner_radius = square;
    visuals.extreme_bg_color = EXTREME;
    visuals.text_edit_bg_color = Some(EXTREME);
    visuals.faint_bg_color = COVER_EMPTY;
    visuals.selection.bg_fill = SELECT_BG;
    visuals.selection.stroke = egui::Stroke::new(1.0, ACCENT);
    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.corner_radius = square;
        widget.expansion = 0.0;
    }
    visuals.widgets.noninteractive.weak_bg_fill = PANEL;
    visuals.widgets.noninteractive.bg_fill = PANEL;
    visuals.widgets.noninteractive.bg_stroke = hairline;
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, TEXT);
    visuals.widgets.inactive.weak_bg_fill = COVER_EMPTY;
    visuals.widgets.inactive.bg_fill = COVER_EMPTY;
    visuals.widgets.inactive.bg_stroke = egui::Stroke::NONE;
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, TEXT);
    visuals.widgets.hovered.weak_bg_fill = SELECT_BG;
    visuals.widgets.hovered.bg_fill = SELECT_BG;
    visuals.widgets.hovered.bg_stroke = hairline;
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, TEXT);
    visuals.widgets.active.weak_bg_fill = SELECT_BG;
    visuals.widgets.active.bg_fill = SELECT_BG;
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0, ACCENT);
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.5, TEXT);
    visuals.widgets.open.weak_bg_fill = PANEL;
    visuals.widgets.open.bg_fill = PANEL;
    visuals.widgets.open.bg_stroke = hairline;
    visuals.widgets.open.fg_stroke = egui::Stroke::new(1.0, TEXT);
    ctx.set_visuals(visuals);

    ctx.global_style_mut(|style| {
        use egui::FontFamily::{Monospace, Proportional};
        use egui::TextStyle::{Body, Button, Heading, Monospace as MonoStyle, Small};
        style.text_styles = [
            (Heading, egui::FontId::new(22.0, Proportional)),
            (Body, egui::FontId::new(14.0, Proportional)),
            (Button, egui::FontId::new(14.0, Proportional)),
            (Small, egui::FontId::new(13.0, Proportional)),
            (MonoStyle, egui::FontId::new(13.0, Monospace)),
        ]
        .into();
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(10.0, 5.0);
    });
}
