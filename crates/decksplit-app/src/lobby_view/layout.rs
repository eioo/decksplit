//! Layout controls: selected state is persisted layout choice, focus is separate.

use decksplit_core::geometry::{LayoutChoice, compute_layout};

use crate::labels::resolved_layout_label;
use crate::model::State;
use crate::theme::icons;
use crate::ui::{CAPTION, CAPTION_MED, Ui, focusable_with, icon};
use rune::{El, col, el, row, text};

pub fn layout_id(choice: LayoutChoice) -> &'static str {
    match choice {
        LayoutChoice::TopBottom => "top_bottom",
        LayoutChoice::LeftRight => "left_right",
        LayoutChoice::Automatic => "automatic",
    }
}

fn mini_layout(choice: LayoutChoice, slots: usize, selected: bool, ui: &Ui) -> El {
    let resolved = choice.resolve(slots.max(1));
    let rects = compute_layout(28, 18, slots.max(1), resolved);
    let fill_region = if selected {
        ui.p.selection_border
    } else {
        ui.p.text_muted
    };
    let mut icon_el = el()
        .size(28.0, 18.0)
        .radius(4.0)
        .fill(ui.p.preview_frame)
        .border(1.0, ui.p.separator);
    for r in rects {
        let x = r.x as f32;
        let y = r.y as f32;
        let w = (r.w as f32 - 2.0).max(2.0);
        let h = (r.h as f32 - 2.0).max(2.0);
        icon_el = icon_el.child(
            el().absolute(x + 1.0, y + 1.0)
                .size(w, h)
                .radius(1.0)
                .fill(fill_region),
        );
    }
    icon_el
}

fn layout_tile(s: &State, choice: LayoutChoice, ui: &Ui) -> El {
    let slots = s.lobby.active_slot_count();
    let supported = choice.support(slots.max(1)).is_ok();
    let selected = s.lobby.layout == choice;
    let label = choice.label();
    let key = format!("layout:{}", layout_id(choice));
    let base = row()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .h(if ui.comfortable() { 52.0 } else { 46.0 })
        .px(if ui.compact() { 8.0 } else { 6.0 })
        .gap(5.0)
        .center_y()
        .radius(10.0)
        .fill(if selected {
            ui.p.surface_raised
        } else {
            ui.p.surface
        })
        .border(
            if selected { 1.5 } else { 1.0 },
            if selected {
                ui.p.selection_border
            } else {
                ui.p.separator
            },
        )
        .hover_fill(if selected {
            ui.p.surface_raised
        } else {
            ui.p.surface_hover
        })
        .press_fill(ui.p.surface_pressed)
        .child(mini_layout(choice, slots, selected, ui))
        .child(
            col().grow(1.0).shrink().min_w(0.0).child(
                text(label)
                    .font(CAPTION_MED)
                    .color(if supported {
                        if selected {
                            ui.p.text_primary
                        } else {
                            ui.p.text_secondary
                        }
                    } else {
                        ui.p.text_disabled
                    })
                    .truncate(),
            ),
        );
    if selected {
        let tile = base.child(icon(&icons::CHECK, 16.0, ui.p.selection_border));
        if supported {
            return focusable_with(
                row_props(tile),
                key,
                format!("Layout: {label}, selected"),
                ui,
            )
            .on_press(move |s: &mut State| s.select_layout(choice));
        }
        return tile;
    }
    if !supported {
        let reason = choice.support(slots.max(1)).err().unwrap_or("Unavailable");
        return el()
            .key(key)
            .role("button")
            .label(format!("{label} — unavailable: {reason}"))
            .disabled(true)
            .aria_disabled(true)
            .focusable(false)
            .grow(1.0)
            .shrink()
            .min_w(0.0)
            .h(if ui.comfortable() { 52.0 } else { 46.0 })
            .px(if ui.compact() { 8.0 } else { 6.0 })
            .gap(5.0)
            .center_y()
            .radius(10.0)
            .fill(ui.p.surface)
            .border(1.0, ui.p.separator)
            .opacity(0.55)
            .child(mini_layout(choice, slots, false, ui))
            .child(
                text(label)
                    .font(CAPTION_MED)
                    .color(ui.p.text_disabled)
                    .truncate(),
            );
    }
    focusable_with(row_props(base), key, format!("Layout: {label}"), ui)
        .on_press(move |s: &mut State| s.select_layout(choice))
}

// `focusable_with` applies focus/key/press handling to the already styled tile row.
fn row_props(tile: El) -> El {
    tile
}

pub fn layout_controls(s: &State, ui: &Ui) -> El {
    let slots = s.lobby.active_slot_count();
    let row_el = row()
        .key("layout-controls")
        .w_full()
        .gap(8.0)
        .child(layout_tile(s, LayoutChoice::TopBottom, ui))
        .child(layout_tile(s, LayoutChoice::LeftRight, ui))
        .child(layout_tile(s, LayoutChoice::Automatic, ui));
    let resolved_text = if slots == 0 {
        "Add a controller to choose a layout".to_string()
    } else {
        resolved_layout_label(s.lobby.layout, slots)
    };
    let mut resolved_col = col().w_full().gap(4.0).child(
        text(resolved_text)
            .key("layout-resolved")
            .font(CAPTION_MED)
            .color(ui.p.text_secondary)
            .w_full()
            .wrap(),
    );
    if slots >= 3 {
        resolved_col = resolved_col.child(
            text("Automatic only until 3/4-player layouts are verified")
                .key("layout-note")
                .font(CAPTION)
                .color(ui.p.warning)
                .w_full()
                .wrap(),
        );
    }
    let mut body = col().w_full().gap(8.0).child(row_el).child(resolved_col);
    if let Some(error) = &s.layout_error {
        body = body.child(
            text(error.clone())
                .key("layout-error")
                .role("alert")
                .font(CAPTION)
                .color(ui.p.error)
                .w_full()
                .wrap(),
        );
    }
    body
}
