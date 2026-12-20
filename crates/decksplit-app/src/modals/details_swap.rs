//! Position swap picker and confirmation subviews inside player details.

use crate::modals::{dialog_shell, modal_backdrop};
use crate::model::{Overlay, State};
use crate::theme::icons;
use crate::ui::{
    BODY_MED, CAPTION, CAPTION_MED, Ui, avatar, focusable, icon, primary_button, secondary_button,
};
use rune::{El, Tx, col, row, text};

fn player_avatar(s: &State, id: &str, name: &str, size: f32, ui: &Ui) -> El {
    let color = s.player_color(id);
    let initial = name
        .chars()
        .find(|c| !c.is_whitespace())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".into());
    avatar(&initial, color, size, true, ui)
}

pub(super) fn swap_view(s: &State, ui: &Ui) -> El {
    let Some(Overlay::PlayerDetails { player_id, .. }) = s.overlay.as_ref() else {
        return col();
    };
    let Some(current) = s.lobby.players.iter().find(|p| p.id == *player_id).cloned() else {
        return col();
    };
    let current_pos = s.lobby.active_position(&current.id).unwrap_or(0);
    let active = s.lobby.active_slots();
    let targets: Vec<_> = active
        .iter()
        .filter(|slot| slot.player_id != current.id)
        .collect();

    let mut body = col().w_full().gap(10.0).child(
        text(format!(
            "{} is in Player {}. Choose who to swap positions with.",
            current.display_name, current_pos
        ))
        .font(BODY_MED)
        .color(ui.p.text_primary)
        .w_full()
        .wrap(),
    );
    body = body.child(
        text("Swapping changes output order only. Controllers, aliases and player colors stay attached to each player.")
            .font(CAPTION)
            .color(ui.p.text_secondary)
            .w_full()
            .wrap(),
    );

    if targets.is_empty() {
        body = body.child(
            text("No other active player is available to swap with.")
                .font(CAPTION)
                .color(ui.p.warning)
                .wrap(),
        );
    }
    for (index, slot) in targets.iter().enumerate() {
        let target_id = slot.player_id.clone();
        let target_pos = s.lobby.active_position(&target_id).unwrap_or(0);
        let label = format!(
            "Swap {} with {}, Player {}",
            current.display_name, slot.display_name, target_pos
        );
        let mut item = focusable(
            format!("dialog.player_details.swap_target:{}", target_id),
            label,
            ui,
        )
        .w_full()
        .h(if ui.comfortable() { 64.0 } else { 58.0 })
        .px(12.0)
        .gap(12.0)
        .center_y()
        .radius(12.0)
        .fill(ui.p.surface_raised)
        .border(1.0, ui.p.separator)
        .hover_fill(ui.p.surface_hover)
        .press_fill(ui.p.surface_pressed)
        .on_press(move |s: &mut State, tx: &mut Tx| s.pick_swap_target(&target_id, tx))
        .child(player_avatar(
            s,
            &slot.player_id,
            &slot.display_name,
            40.0,
            ui,
        ))
        .child(
            col()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .gap(1.0)
                .child(
                    row()
                        .gap(8.0)
                        .center_y()
                        .child(
                            text(slot.display_name.clone())
                                .font(BODY_MED)
                                .color(ui.p.text_primary)
                                .truncate(),
                        )
                        .child(
                            text(format!("Player {target_pos}"))
                                .font(CAPTION_MED)
                                .color(s.player_color(&slot.player_id).accent),
                        ),
                )
                .child(
                    text(slot.controller_name.clone())
                        .font(CAPTION)
                        .color(ui.p.text_secondary)
                        .truncate(),
                ),
        )
        .child(icon(&icons::SWAP, 18.0, ui.p.text_secondary));
        if index == 0 {
            item = item.autofocus();
        }
        body = body.child(item);
    }

    body = body.child(
        row().w_full().justify_end().child(
            secondary_button("dialog.player_details.swap_cancel", "Back", ui)
                .on_press(|s: &mut State, tx: &mut Tx| s.close_overlay(tx)),
        ),
    );

    let dialog = dialog_shell(
        "player-details-dialog",
        "player-details-title",
        "Swap screen position",
        560.0,
        s.modal_opener(),
        "dialog.player_details.back",
        "Back",
        ui,
    )
    .child(body);
    modal_backdrop("player-details-backdrop", ui, dialog)
}

fn player_summary(
    s: &State,
    id: &str,
    name: &str,
    controller: &str,
    position: usize,
    ui: &Ui,
) -> El {
    row()
        .w_full()
        .padding(12.0)
        .gap(10.0)
        .center_y()
        .radius(12.0)
        .fill(ui.p.surface_raised)
        .border(1.0, ui.p.separator)
        .child(player_avatar(s, id, name, 38.0, ui))
        .child(
            col()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .gap(1.0)
                .child(
                    text(format!("Player {position} · {name}"))
                        .font(BODY_MED)
                        .color(ui.p.text_primary)
                        .truncate(),
                )
                .child(
                    text(controller.to_string())
                        .font(CAPTION)
                        .color(ui.p.text_secondary)
                        .truncate(),
                ),
        )
}

pub(super) fn swap_confirm_view(s: &State, ui: &Ui, target_id: &str) -> El {
    let Some(Overlay::PlayerDetails { player_id, .. }) = s.overlay.as_ref() else {
        return col();
    };
    let active = s.lobby.active_slots();
    let current = active.iter().find(|slot| slot.player_id == *player_id);
    let target = active.iter().find(|slot| slot.player_id == target_id);
    let (Some(current), Some(target)) = (current, target) else {
        let dialog = dialog_shell(
            "player-details-dialog",
            "player-details-title",
            "Swap screen position",
            560.0,
            s.modal_opener(),
            "dialog.player_details.back",
            "Back",
            ui,
        )
        .child(
            text("One of these players is no longer active, so the swap cannot continue.")
                .font(CAPTION)
                .color(ui.p.warning)
                .wrap(),
        )
        .child(
            row().w_full().justify_end().child(
                secondary_button("dialog.player_details.swap_back", "Back", ui)
                    .on_press(|s: &mut State, tx: &mut Tx| s.back_to_swap_list(tx)),
            ),
        );
        return modal_backdrop("player-details-backdrop", ui, dialog);
    };
    let pos_a = s.lobby.active_position(&current.player_id).unwrap_or(0);
    let pos_b = s.lobby.active_position(&target.player_id).unwrap_or(0);

    let body = col()
        .w_full()
        .gap(10.0)
        .child(player_summary(
            s,
            &current.player_id,
            &current.display_name,
            &current.controller_name,
            pos_a,
            ui,
        ))
        .child(
            row().w_full().justify_center().child(icon(&icons::SWAP, 20.0, ui.p.text_secondary)),
        )
        .child(player_summary(
            s,
            &target.player_id,
            &target.display_name,
            &target.controller_name,
            pos_b,
            ui,
        ))
        .child(
            text(format!(
                "After confirm: {} moves to Player {} and {} moves to Player {}. Controllers, aliases and player colors stay attached to each player; only output order changes.",
                target.display_name, pos_a, current.display_name, pos_b
            ))
            .key("dialog.player_details.swap_summary")
            .font(CAPTION)
            .color(ui.p.text_secondary)
            .w_full()
            .wrap(),
        );

    let mut dialog = dialog_shell(
        "player-details-dialog",
        "player-details-title",
        "Confirm swap",
        560.0,
        s.modal_opener(),
        "dialog.player_details.back",
        "Back",
        ui,
    )
    .child(body);
    if let Some(error) = &s.modal_error {
        dialog = dialog.child(
            text(error.clone())
                .key("dialog.player_details.error")
                .role("alert")
                .font(CAPTION)
                .color(ui.p.error)
                .w_full()
                .wrap(),
        );
    }
    let target_for_confirm = target.player_id.clone();
    dialog = dialog.child(
        row()
            .w_full()
            .justify_end()
            .gap(8.0)
            .child(
                secondary_button("dialog.player_details.swap_back", "Choose another", ui)
                    .on_press(|s: &mut State, tx: &mut Tx| s.back_to_swap_list(tx)),
            )
            .child(
                primary_button("dialog.player_details.swap_confirm", "Swap positions", ui)
                    .autofocus()
                    .on_press(move |s: &mut State, tx: &mut Tx| {
                        s.confirm_swap(&target_for_confirm, tx)
                    }),
            ),
    );
    modal_backdrop("player-details-backdrop", ui, dialog)
}
