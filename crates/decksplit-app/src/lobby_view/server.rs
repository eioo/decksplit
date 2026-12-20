//! Optional server endpoint card.

use decksplit_core::validate_server;

use crate::model::State;
use crate::ui::{BODY, SMALL, Ui, badge, card, secondary_button, section_title};
use rune::{El, Tx, row, text, text_input};

pub(super) fn server_card(s: &State, ui: &Ui) -> El {
    let text_value = s.server_input.text.clone();
    let validation = validate_server(&text_value);
    let invalid = validation.is_err();
    let input = text_input(&s.server_input, BODY)
        .key("server-input")
        .label("Server address")
        .placeholder("Manual LAN, or host:port", ui.p.faint)
        .color(ui.p.text)
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .h(44.0)
        .px(12.0)
        .radius(10.0)
        .fill(ui.p.bg)
        .border(1.0, if invalid { ui.p.danger } else { ui.p.border })
        .focus_border(ui.p.focus)
        .on_edit(|s: &mut State| &mut s.server_input)
        .on_input_change(|s: &mut State, _tx: &mut Tx| s.sync_server())
        .on_submit(|s: &mut State, _tx: &mut Tx| s.sync_server())
        .on_focus_change_any(|focused, tx| {
            if focused {
                tx.scroll_into_view("server-input");
            }
        });

    let mut input_row = row().w_full().gap(8.0).items_start().child(input);
    if !text_value.is_empty() {
        input_row = input_row.child(
            secondary_button("server-clear", "Clear", ui)
                .h(44.0)
                .px(12.0)
                .on_press(|s: &mut State| s.clear_server()),
        );
    }

    let helper = if let Err(reason) = validation {
        (reason, ui.p.danger)
    } else if text_value.trim().is_empty() {
        (
            "Manual LAN — no server address is forced.".to_string(),
            ui.p.muted,
        )
    } else {
        (
            "Optional endpoint passed to every simulated slot.".to_string(),
            ui.p.muted,
        )
    };

    card("server-card", ui)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(section_title("Server", ui))
                .child(badge("Optional", ui.p.muted, ui.p.elevated)),
        )
        .child(input_row)
        .child(
            text(helper.0)
                .key("server-helper")
                .role(if invalid { "alert" } else { "status" })
                .font(SMALL)
                .color(helper.1)
                .w_full()
                .wrap(),
        )
}
