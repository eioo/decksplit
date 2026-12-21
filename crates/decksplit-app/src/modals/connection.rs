//! Connection dialog: draft LAN/server editing with explicit Apply or Cancel.

use decksplit_core::validate_server;

use crate::modals::{dialog_shell, modal_backdrop};
use crate::model::State;
use crate::theme::icons;
use crate::ui::{
    BODY, BODY_MED, CAPTION, CAPTION_MED, Ui, focusable, icon, primary_button, secondary_button,
};
use rune::{Align, Color, El, Tx, col, el, row, text, text_input};

pub(super) fn connection_modal(s: &State, ui: &Ui) -> El {
    let draft_text = s.server_input.text.trim().to_string();
    let validation = validate_server(&s.server_input.text);
    let is_valid = validation.is_ok();
    let selected_lan = draft_text.is_empty();

    let lan = focusable(
        "dialog.connection.lan",
        "Use local network (manual LAN)",
        ui,
    )
    .role("radio")
    .checked(selected_lan)
    .w_full()
    .h(if ui.comfortable() { 56.0 } else { 50.0 })
    .px(14.0)
    .gap(12.0)
    .center_y()
    .radius(12.0)
    .fill(if selected_lan {
        ui.p.surface_raised
    } else {
        ui.p.surface
    })
    .border(
        if selected_lan { 1.5 } else { 1.0 },
        if selected_lan {
            ui.p.selection_border
        } else {
            ui.p.separator
        },
    )
    .hover_fill(ui.p.surface_hover)
    .press_fill(ui.p.surface_pressed)
    .on_press(|s: &mut State, tx: &mut Tx| {
        s.clear_server_draft(tx);
        tx.focus("dialog.connection.input", true);
    })
    .child(
        el().size(22.0, 22.0)
            .center()
            .radius(11.0)
            .fill(if selected_lan {
                ui.p.selection_border
            } else {
                Color::TRANSPARENT
            })
            .border(
                1.5,
                if selected_lan {
                    ui.p.selection_border
                } else {
                    ui.p.text_muted
                },
            )
            .child(if selected_lan {
                icon(&icons::CHECK, 14.0, ui.p.on_action)
            } else {
                el()
            }),
    )
    .child(
        col()
            .grow(1.0)
            .shrink()
            .min_w(0.0)
            .gap(1.0)
            .child(
                text("Local network")
                    .font(BODY_MED)
                    .color(ui.p.text_primary),
            )
            .child(
                text("Manual LAN · leave the server address unset (no forced server)")
                    .font(CAPTION)
                    .color(ui.p.text_secondary)
                    .truncate(),
            ),
    );

    let input = text_input(&s.server_input, BODY)
        .key("dialog.connection.input")
        .label("Server address")
        .placeholder("host:port, for example 192.168.1.20:25565", ui.p.text_muted)
        .single_line()
        .autofocus()
        .color(ui.p.text_primary)
        .w_full()
        .h(if ui.comfortable() { 46.0 } else { 42.0 })
        .px(12.0)
        .align(Align::Center)
        .align_y(Align::Center)
        .radius(10.0)
        .fill(ui.p.preview_frame)
        .border(1.0, if is_valid { ui.p.separator } else { ui.p.error })
        .invalid(!is_valid)
        .focus_border(ui.p.focus)
        .on_edit(|s: &mut State| &mut s.server_input)
        .on_input_change(|s: &mut State, tx: &mut Tx| s.connection_draft_changed(tx));

    let dedicated = col()
        .key("dialog.connection.server-card")
        .w_full()
        .padding(14.0)
        .gap(8.0)
        .radius(12.0)
        .fill(if selected_lan {
            ui.p.surface
        } else {
            ui.p.surface_raised
        })
        .border(
            if !selected_lan { 1.5 } else { 1.0 },
            if !selected_lan && is_valid {
                ui.p.selection_border
            } else {
                ui.p.separator
            },
        )
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(8.0)
                .child(
                    text("Dedicated server")
                        .font(BODY_MED)
                        .color(ui.p.text_primary),
                )
                .child(
                    text("Optional host:port")
                        .font(CAPTION)
                        .color(ui.p.text_secondary),
                ),
        )
        .child(input);

    let mut body = col()
        .key("connection-dialog-body")
        .w_full()
        .gap(10.0)
        .child(lan)
        .child(dedicated);

    if let Err(reason) = &validation {
        body = body.child(
            row()
                .w_full()
                .gap(8.0)
                .items_start()
                .child(icon(&icons::ERROR, 18.0, ui.p.error))
                .child(
                    text(reason.clone())
                        .key("dialog.connection.error")
                        .role("alert")
                        .font(CAPTION)
                        .color(ui.p.error)
                        .grow(1.0)
                        .shrink()
                        .wrap(),
                ),
        );
    } else {
        body = body.child(
            text(if s.server_input.text.trim().is_empty() {
                "LAN chosen. Apply leaves the server override unset."
            } else {
                "Valid endpoint shape. Apply commits it to the lobby; Cancel keeps the previous choice."
            })
            .key("dialog.connection.helper")
            .role("status")
            .font(CAPTION)
            .color(ui.p.text_secondary)
            .w_full()
            .wrap(),
        );
    }
    if let Some(error) = &s.modal_error {
        body = body.child(
            text(error.clone())
                .key("dialog.connection.apply_error")
                .role("alert")
                .font(CAPTION)
                .color(ui.p.error)
                .w_full()
                .wrap(),
        );
    }

    let apply = if is_valid {
        primary_button("dialog.connection.apply", "Apply", ui)
            .on_press(|s: &mut State, tx: &mut Tx| s.apply_connection(tx))
    } else {
        let reason = validation.err().unwrap_or_default();
        el().key("dialog.connection.apply")
            .role("button")
            .label(format!("Apply — unavailable: {reason}"))
            .disabled(true)
            .aria_disabled(true)
            .focusable(false)
            .h(if ui.comfortable() { 52.0 } else { 46.0 })
            .px(18.0)
            .center()
            .radius(10.0)
            .fill(ui.p.surface_raised)
            .border(1.0, ui.p.separator)
            .child(text("Apply").font(CAPTION_MED).color(ui.p.text_disabled))
    };

    let dialog = dialog_shell(
        "connection-dialog",
        "connection-dialog-title",
        "Connection",
        580.0,
        s.modal_opener(),
        "dialog.connection.close",
        "Close",
        ui,
    )
    .child(
        text("Choose how simulated slots would connect. Nothing on the network is contacted.")
            .font(CAPTION)
            .color(ui.p.text_secondary)
            .w_full()
            .wrap(),
    )
    .child(body)
    .child(
        row()
            .w_full()
            .justify_end()
            .gap(8.0)
            .child(
                secondary_button("dialog.connection.cancel", "Cancel", ui)
                    .on_press(|s: &mut State, tx: &mut Tx| s.close_overlay(tx)),
            )
            .child(apply),
    );

    modal_backdrop("connection-backdrop", ui, dialog)
}
