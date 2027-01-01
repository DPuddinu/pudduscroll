use eframe::egui;

use crate::ui::{DEFAULT_RAIL_WEIGHTS, HAIRLINE, RAIL_PANES, RAIL_SPLIT};

pub(in crate::ui) fn rail_splitter(ui: &mut egui::Ui) -> (Option<f32>, bool) {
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

pub(in crate::ui) fn apply_rail_drag(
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

pub(in crate::ui) fn rail_pane_heights(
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

pub(in crate::ui) fn rail_weights_from(heights: [f32; RAIL_PANES]) -> [f32; RAIL_PANES] {
    let sum: f32 = heights.iter().sum();
    if sum <= 0.0 {
        return DEFAULT_RAIL_WEIGHTS;
    }
    std::array::from_fn(|i| heights[i] / sum)
}

pub(in crate::ui) fn section_scroll(ui: &mut egui::Ui, salt: &str) -> egui::ScrollArea {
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
