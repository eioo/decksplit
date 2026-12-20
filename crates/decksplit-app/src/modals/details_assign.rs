//! Controller assignment capture subview inside player details.

use crate::labels::{assignment_player_name, controller_owner_name};
use crate::modals::{dialog_shell, modal_backdrop};
use crate::model::State;
use crate::theme::icons;
use crate::ui::{
    BODY_MED, CAPTION, CAPTION_MED, Ui, focusable, icon, primary_button, secondary_button,
};
use rune::{El, Tx, col, el, row, text};

pub(super) fn assign_view(s: &State, ui: &Ui) -> El {
    let Some(flow) = s.lobby.assignment.as_ref() else {
        let dialog = dialog_shell(
            "player-details-dialog",
            "player-details-title",
            "Assign controller",
            560.0,
            s.modal_opener(),
            "dialog.player_details.back",
            "Back",
            ui,
        )
        .child(
            text("No controller capture is active. Go back and choose Assign controller from player details.")
                .font(BODY_MED)
                .color(ui.p.text_secondary)
                .wrap(),
        );
        return modal_backdrop("player-details-backdrop", ui, dialog);
    };

    let captured = flow.captured.clone();
    let player_name = assignment_player_name(s);
    let controllers: Vec<_> = s
        .lobby
        .controllers
        .iter()
        .filter(|c| c.connected)
        .cloned()
        .collect();

    let mut dialog = dialog_shell(
        "player-details-dialog",
        "player-details-title",
        "Assign controller",
        580.0,
        s.modal_opener(),
        "dialog.player_details.back",
        "Back",
        ui,
    )
    .child(
        text(format!("Choose the controller for {player_name}"))
            .key("dialog.player_details.assign_instruction")
            .font(BODY_MED)
            .color(ui.p.text_primary)
            .w_full()
            .wrap(),
    )
    .child(
        text("Fixture simulation: each row below stands in for one deliberate button press. Live controller capture arrives in M3; ambiguous controllers are never chosen automatically.")
            .font(CAPTION)
            .color(ui.p.text_secondary)
            .w_full()
            .wrap(),
    );

    let mut list = col().key("capture-list").w_full().gap(6.0);
    for (index, controller) in controllers.iter().enumerate() {
        let live_id = controller.live_id.clone();
        let is_captured = captured
            .as_ref()
            .is_some_and(|c| c.live_id == controller.live_id);
        let owner = controller_owner_name(s, &controller.live_id);
        let owner_text = match &owner {
            Some(name) if name == &player_name => format!(" · currently on {player_name}"),
            Some(name) => format!(" · assigned to {name}"),
            None => String::new(),
        };
        let conflict = owner.is_some_and(|o| o != player_name);
        let mut button = focusable(
            format!("dialog.player_details.capture:{}", controller.live_id),
            format!("Simulate a button press on {}", controller.name),
            ui,
        )
        .w_full()
        .px(12.0)
        .py(10.0)
        .gap(10.0)
        .center_y()
        .radius(10.0)
        .fill(ui.p.surface_raised)
        .border(
            if is_captured { 1.5 } else { 1.0 },
            if is_captured {
                ui.p.selection_border
            } else {
                ui.p.separator
            },
        )
        .hover_fill(ui.p.surface_hover)
        .press_fill(ui.p.surface_pressed)
        .on_press(move |s: &mut State, tx: &mut Tx| s.capture_controller(&live_id, tx))
        .child(
            el().size(34.0, 34.0)
                .center()
                .radius(17.0)
                .fill(ui.p.surface)
                .child(icon(&icons::CONTROLLER, 18.0, ui.p.text_secondary)),
        )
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
                    text(format!("{}{}", controller.identity_kind, owner_text))
                        .font(CAPTION)
                        .color(if conflict {
                            ui.p.warning
                        } else {
                            ui.p.text_secondary
                        })
                        .truncate(),
                ),
        )
        .child(if is_captured {
            row()
                .gap(5.0)
                .center_y()
                .child(icon(&icons::CHECK, 16.0, ui.p.selection_border))
                .child(
                    text("Captured")
                        .font(CAPTION_MED)
                        .color(ui.p.selection_border),
                )
        } else {
            row().child(
                text("Simulate press")
                    .font(CAPTION_MED)
                    .color(ui.p.text_secondary),
            )
        });
        if captured.is_none() && index == 0 {
            button = button.autofocus();
        }
        list = list.child(button);
    }
    if controllers.is_empty() {
        list = list.child(
            text("No connected controllers. Go back and reconnect a fixture controller in Settings first.")
                .font(CAPTION)
                .color(ui.p.warning)
                .wrap(),
        );
    }
    dialog = dialog.child(list);

    if let Some(capture) = &captured {
        let conflict = capture
            .conflict_player
            .as_deref()
            .filter(|other| *other != "Player");
        let detail = if capture.persistent {
            format!(
                "{} — will be remembered by its opaque identity.",
                capture.identity_kind
            )
        } else {
            format!(
                "{} — assigned for this session only; it will ask again after reconnect.",
                capture.identity_kind
            )
        };
        let mut result = col()
            .key("dialog.player_details.capture_result")
            .w_full()
            .padding(12.0)
            .gap(4.0)
            .radius(10.0)
            .fill(ui.p.surface_raised)
            .border(
                if conflict.is_some() { 1.5 } else { 1.0 },
                if conflict.is_some() {
                    ui.p.warning
                } else {
                    ui.p.selection_border
                },
            )
            .child(
                text(format!("Captured: {}", capture.name))
                    .role("status")
                    .font(BODY_MED)
                    .color(ui.p.text_primary),
            )
            .child(
                text(detail)
                    .font(CAPTION)
                    .color(ui.p.text_secondary)
                    .w_full()
                    .wrap(),
            );
        if let Some(other) = conflict {
            result = result.child(
                text(format!(
                    "Already assigned to {other}. Confirm cannot silently steal it; use Move controller to reassign deliberately."
                ))
                .font(CAPTION)
                .color(ui.p.warning)
                .w_full()
                .wrap(),
            );
        }
        dialog = dialog.child(result);
    }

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

    let has_conflict = captured
        .as_ref()
        .and_then(|c| c.conflict_player.as_ref())
        .is_some_and(|other| other != "Player");
    let has_capture = captured.is_some();

    let mut buttons = row().w_full().justify_end().gap(8.0).child(
        secondary_button("dialog.player_details.assign_cancel", "Back", ui)
            .on_press(|s: &mut State, tx: &mut Tx| s.cancel_assignment_subview(tx)),
    );
    if has_conflict {
        buttons = buttons
            .child(
                secondary_button("dialog.player_details.confirm", "Confirm", ui)
                    .on_press(|s: &mut State, tx: &mut Tx| s.confirm_assignment(false, tx)),
            )
            .child(
                primary_button("dialog.player_details.move", "Move controller", ui)
                    .on_press(|s: &mut State, tx: &mut Tx| s.confirm_assignment(true, tx)),
            );
    } else {
        let confirm = primary_button("dialog.player_details.confirm", "Confirm", ui)
            .on_press(|s: &mut State, tx: &mut Tx| s.confirm_assignment(false, tx));
        buttons = buttons.child(if has_capture {
            confirm.autofocus()
        } else {
            confirm
        });
    }
    dialog = dialog.child(buttons);

    modal_backdrop("player-details-backdrop", ui, dialog)
}
