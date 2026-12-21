//! Compact app header with original wordmark, mode indicator and Settings entry.

use crate::model::{Overlay, State};
use crate::theme::icons;
use crate::ui::{BUTTON_SMALL, CAPTION_MED, Ui, WORDMARK, brand_mark, focusable, icon};
use rune::{El, el, row, text};

pub fn header(s: &State, ui: &Ui) -> El {
    let mark = brand_mark(ui, if ui.comfortable() { 38.0 } else { 34.0 });
    let (indicator_key, indicator_label, indicator_text, tone) = if s.catalog.live_ui() {
        (
            "catalog-indicator",
            "Live Prism catalog with live controllers — Play launches isolated Minecraft slots",
            "Live Prism",
            ui.p.success,
        )
    } else {
        (
            "fixture-indicator",
            "Fixture mode — no game is launched and no devices are accessed",
            "Fixture mode",
            ui.p.warning,
        )
    };
    let indicator = el()
        .key(indicator_key)
        .role("status")
        .label(indicator_label)
        .px(12.0)
        .py(6.0)
        .gap(7.0)
        .center_y()
        .radius(999.0)
        .fill(ui.p.surface_raised)
        .border(1.0, tone.alpha(0.35))
        .child(el().size(8.0, 8.0).radius(4.0).fill(tone))
        .child(text(indicator_text).font(CAPTION_MED).color(tone));

    let settings = focusable("settings", "Open settings menu", ui)
        .h(if ui.comfortable() { 44.0 } else { 40.0 })
        .px(12.0)
        .gap(8.0)
        .center_y()
        .radius(10.0)
        .fill(rune::Color::TRANSPARENT)
        .border(1.0, rune::Color::TRANSPARENT)
        .hover_fill(ui.p.surface_hover)
        .press_fill(ui.p.surface_pressed)
        .on_press(|s: &mut State| s.open_overlay(Overlay::Menu))
        .child(icon(&icons::GEAR, 20.0, ui.p.text_secondary))
        .child(text("Settings").font(BUTTON_SMALL).color(ui.p.text_primary));

    let inner = row()
        .key("header")
        .w(ui.content_width())
        .py(if ui.comfortable() { 12.0 } else { 8.0 })
        .center_y()
        .justify_between()
        .gap(12.0)
        .child(
            row()
                .gap(if ui.comfortable() { 12.0 } else { 10.0 })
                .center_y()
                .shrink()
                .min_w(0.0)
                .child(mark)
                .child(
                    text("DeckSplit")
                        .role("heading")
                        .level(1)
                        .font(WORDMARK)
                        .color(ui.p.text_primary),
                )
                .child(indicator),
        )
        .child(settings);

    row().w_full().justify_center().child(inner)
}
