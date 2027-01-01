mod glyphs;
mod rail;

use eframe::egui;

pub(super) use glyphs::{Glyph, icon_button, paint_glyph};
pub(super) use rail::{
    apply_rail_drag, rail_pane_heights, rail_splitter, rail_weights_from, section_scroll,
};

use super::{ACCENT, COVER_EMPTY, EXTREME, HAIRLINE, MUTED, PANEL, SELECT_BG, TEXT};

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
