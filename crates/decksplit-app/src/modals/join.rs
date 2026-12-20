//! Join dialog: choose a waiting player or add a fixture player, then assign a controller.

use decksplit_core::PlayerControllerStatus;

use crate::labels::controller_name;
use crate::modals::{dialog_shell, modal_backdrop};
use crate::model::State;
use crate::theme::icons;
use crate::ui::{
    BODY_MED, BUTTON, CAPTION, CAPTION_MED, Ui, avatar, focusable, icon, secondary_button,
};
use rune::{El, Tx, col, el, row, text};

fn add_player_button(s: &State, ui: &Ui, autofocus: bool) -> El {
    let full = s.lobby.players.len() >= 4;
    if full {
        el().key("dialog.join.add_player")
            .role("button")
            .label("Add fixture player — unavailable: four local players is the current limit")
            .disabled(true)
            .aria_disabled(true)
            .focusable(false)
            .h(48.0)
            .px(16.0)
            .center()
            .radius(10.0)
            .fill(ui.p.surface_raised)
            .border(1.0, ui.p.separator)
            .child(
                text("Add fixture player")
                    .font(CAPTION_MED)
                    .color(ui.p.text_disabled),
            )
    } else {
        focusable_with_add(ui, autofocus)
    }
}

fn focusable_with_add(ui: &Ui, autofocus: bool) -> El {
    let button = focusable(
        "dialog.join.add_player",
        "Add fixture player (waiting for a controller)",
        ui,
    )
    .h(48.0)
    .px(16.0)
    .gap(8.0)
    .center_y()
    .radius(10.0)
    .fill(ui.p.surface_raised)
    .border(1.0, ui.p.border_subtle)
    .hover_fill(ui.p.surface_hover)
    .press_fill(ui.p.surface_pressed)
    .on_press(|s: &mut State| s.add_fixture_player())
    .child(icon(&icons::USER_PLUS, 18.0, ui.p.text_primary))
    .child(
        text("Add fixture player")
            .font(BUTTON)
            .color(ui.p.text_primary),
    );
    if autofocus {
        button.autofocus()
    } else {
        button
    }
}

pub(super) fn join_modal(s: &State, ui: &Ui) -> El {
    let unassigned_controllers = s.lobby.unassigned_controllers();
    let rows = s.lobby.player_rows();
    let waiting: Vec<_> = rows
        .iter()
        .filter(|row| matches!(row.status, PlayerControllerStatus::Unassigned))
        .collect();
    let roster = s.lobby.players.len();
    let active = s.lobby.active_slot_count();

    let mut controller_list = col().key("dialog.join.controllers").w_full().gap(6.0);
    if unassigned_controllers.is_empty() {
        controller_list = controller_list.child(
            text("No unassigned fixture controller. You can still add a waiting player.")
                .font(CAPTION)
                .color(ui.p.text_secondary)
                .wrap(),
        );
    }
    for controller in &unassigned_controllers {
        controller_list = controller_list.child(
            row()
                .key(format!("dialog.join.controller:{}", controller.live_id))
                .w_full()
                .center_y()
                .gap(10.0)
                .px(12.0)
                .py(8.0)
                .radius(10.0)
                .fill(ui.p.surface_raised)
                .border(1.0, ui.p.separator)
                .child(icon(&icons::CONTROLLER, 18.0, ui.p.text_secondary))
                .child(
                    col()
                        .grow(1.0)
                        .shrink()
                        .min_w(0.0)
                        .gap(1.0)
                        .child(
                            text(controller.name.clone())
                                .font(BODY_MED)
                                .color(ui.p.text_primary)
                                .truncate(),
                        )
                        .child(
                            text(controller.identity_kind.clone())
                                .font(CAPTION)
                                .color(ui.p.text_secondary)
                                .truncate(),
                        ),
                )
                .child(text("Available").font(CAPTION_MED).color(ui.p.success)),
        );
    }

    let mut waiting_list = col().key("dialog.join.waiting").w_full().gap(6.0);
    if waiting.is_empty() {
        waiting_list = waiting_list.child(
            text("No waiting players yet. Add a fixture player below, then assign a controller.")
                .font(CAPTION)
                .color(ui.p.text_secondary)
                .wrap(),
        );
    }
    for row_data in &waiting {
        let id = row_data.player.id.clone();
        let id_for_press = id.clone();
        let color = s.player_color(&id);
        let initial = row_data
            .player
            .display_name
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "?".into());
        let mut item = focusable(
            format!("dialog.join.pick:{}", id),
            format!(
                "Assign a controller to {} — waiting for controller",
                row_data.player.display_name
            ),
            ui,
        )
        .w_full()
        .h(if ui.comfortable() { 62.0 } else { 56.0 })
        .px(12.0)
        .gap(12.0)
        .center_y()
        .radius(12.0)
        .fill(ui.p.surface_raised)
        .border(1.0, ui.p.separator)
        .hover_fill(ui.p.surface_hover)
        .press_fill(ui.p.surface_pressed)
        .on_press(move |s: &mut State| {
            let _ = s.open_assignment_for_player(&id_for_press);
        })
        .child(avatar(&initial, color, 40.0, true, ui))
        .child(
            col()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .gap(1.0)
                .child(
                    text(row_data.player.display_name.clone())
                        .font(BODY_MED)
                        .color(ui.p.text_primary)
                        .truncate(),
                )
                .child(
                    text(format!(
                        "Alias {} · {}",
                        row_data.player.alias,
                        controller_name(&row_data.status)
                    ))
                    .font(CAPTION)
                    .color(ui.p.text_secondary)
                    .truncate(),
                ),
        )
        .child(icon(&icons::CHEVRON_DOWN, 16.0, ui.p.text_secondary));
        if waiting.len() == 1 {
            item = item.autofocus();
        }
        waiting_list = waiting_list.child(item);
    }

    let summary = format!(
        "{active} active · {roster} in lobby · {} controller(s) available",
        unassigned_controllers.len()
    );

    let dialog = dialog_shell(
        "join-dialog",
        "join-dialog-title",
        "Add a player",
        580.0,
        s.modal_opener(),
        "dialog.join.close",
        "Close",
        ui,
    )
    .child(
        text("Simulated join only: choose an unassigned fixture controller for a waiting or newly added fixture player. No live controller input is captured.")
            .font(CAPTION)
            .color(ui.p.text_secondary)
            .w_full()
            .wrap(),
    )
    .child(
        text(summary)
            .key("dialog.join.summary")
            .font(CAPTION_MED)
            .color(ui.p.text_secondary),
    )
    .child(
        col()
            .w_full()
            .gap(6.0)
            .child(text("Available controllers").font(CAPTION_MED).color(ui.p.text_secondary))
            .child(controller_list),
    )
    .child(
        row()
            .w_full()
            .center_y()
            .justify_between()
            .gap(10.0)
            .child(text("Waiting players").font(CAPTION_MED).color(ui.p.text_secondary))
            .child(add_player_button(s, ui, waiting.is_empty())),
    )
    .child(waiting_list)
    .child(
        row().w_full().justify_end().child(
            secondary_button("dialog.join.done", "Done", ui)
                .on_press(|s: &mut State, tx: &mut Tx| s.close_overlay(tx)),
        ),
    );

    modal_backdrop("join-backdrop", ui, dialog)
}
