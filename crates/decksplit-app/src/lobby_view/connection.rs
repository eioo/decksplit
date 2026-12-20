//! Condensed connection row; editing happens in a real draft/apply/cancel dialog.

use crate::model::{Overlay, State};
use crate::theme::icons;
use crate::ui::{BODY_MED, CAPTION, CAPTION_MED, Ui, focusable, icon};
use rune::{El, col, el, text};

pub fn connection_section(s: &State, ui: &Ui) -> El {
    let committed = s.lobby.server.trim();
    let (title, subtitle) = if committed.is_empty() {
        (
            "Local network".to_string(),
            "Manual LAN · no server address forced".to_string(),
        )
    } else {
        (
            committed.to_string(),
            "Server endpoint · applies to every slot".to_string(),
        )
    };
    let label = format!("Connection settings, currently {title}");
    let row_el = focusable("connection.open", label, ui)
        .w_full()
        .h(if ui.comfortable() { 56.0 } else { 50.0 })
        .shrink()
        .px(14.0)
        .gap(12.0)
        .center_y()
        .radius(12.0)
        .fill(ui.p.surface)
        .border(1.0, ui.p.separator)
        .hover_fill(ui.p.surface_raised)
        .press_fill(ui.p.surface_pressed)
        .on_press(|s: &mut State| s.open_overlay(Overlay::Connection))
        .child(
            el().size(38.0, 38.0)
                .center()
                .radius(19.0)
                .fill(ui.p.surface_raised)
                .child(icon(&icons::NETWORK, 19.0, ui.p.text_secondary)),
        )
        .child(
            col()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .gap(1.0)
                .child(
                    text(title.clone())
                        .key("connection-title")
                        .font(BODY_MED)
                        .color(ui.p.text_primary)
                        .truncate(),
                )
                .child(
                    text(subtitle)
                        .font(CAPTION)
                        .color(ui.p.text_secondary)
                        .truncate(),
                ),
        )
        .child(icon(&icons::CHEVRON_DOWN, 18.0, ui.p.text_secondary));

    col()
        .key("connection-section")
        .w_full()
        .shrink()
        .gap(6.0)
        .child(
            text("Connection")
                .font(CAPTION_MED)
                .color(ui.p.text_secondary),
        )
        .child(row_el)
}
