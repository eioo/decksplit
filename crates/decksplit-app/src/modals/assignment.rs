//! Controller assignment capture, conflict and confirm dialog.

use crate::modals::{dialog_shell, modal_backdrop};
use crate::model::{State, assignment_player_name, controller_owner_name};
use crate::ui::{
    BODY, BODY_MED, LABEL, SMALL, TINY, Ui, badge, focusable, primary_button, secondary_button,
};
use rune::{El, Tx, col, row, text};

pub(super) fn assignment_modal(s: &State, ui: &Ui) -> El {
    let Some(flow) = s.lobby.assignment.as_ref() else {
        let dialog = dialog_shell(
            "assignment-dialog",
            "assignment-dialog-title",
            "Assign controller",
            560.0,
            "play",
            ui,
        )
        .child(
            text("No controller capture is active. Close this dialog and choose Assign on a player row.")
                .font(BODY)
                .color(ui.p.muted)
                .wrap(),
        );
        return modal_backdrop("assignment-backdrop", ui, dialog);
    };

    let player_id = flow.player_id.clone();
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
        "assignment-dialog",
        "assignment-dialog-title",
        "Assign controller",
        580.0,
        format!("assign:{player_id}"),
        ui,
    )
    .child(
        text(format!("Press any button on the controller for {player_name}"))
            .key("assignment-instruction")
            .font(BODY_MED)
            .color(ui.p.text)
            .w_full()
            .wrap(),
    )
    .child(
        text("Fixture capture: the buttons below simulate one deliberate hardware press. Live controller input and capturing arrive in M3.")
            .font(SMALL)
            .color(ui.p.muted)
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
        let mut button = focusable(
            format!("capture:{}", controller.live_id),
            format!("Simulate a button press on {}", controller.name),
            ui,
        )
        .w_full()
        .px(12.0)
        .py(9.0)
        .gap(10.0)
        .center_y()
        .radius(10.0)
        .fill(if is_captured {
            ui.p.success_bg
        } else {
            ui.p.elevated
        })
        .border(
            if is_captured { 1.5 } else { 1.0 },
            if is_captured {
                ui.p.accent
            } else {
                ui.p.border
            },
        )
        .hover_fill(if is_captured {
            ui.p.success_bg
        } else {
            ui.p.hover
        })
        .press_fill(ui.p.press)
        .on_press(move |s: &mut State, tx: &mut Tx| s.capture_controller(&live_id, tx))
        .child(
            col()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .gap(1.0)
                .child(
                    text(format!("{} — press a button", controller.name))
                        .font(LABEL)
                        .color(ui.p.text)
                        .truncate(),
                )
                .child(
                    text(format!("{}{}", controller.identity_kind, owner_text))
                        .font(TINY)
                        .color(if owner.is_some_and(|o| o != player_name) {
                            ui.p.warn
                        } else {
                            ui.p.muted
                        })
                        .truncate(),
                ),
        )
        .child(if is_captured {
            badge("Captured", ui.p.focus, ui.p.success_bg)
        } else {
            badge("Fixture press", ui.p.muted, ui.p.surface)
        });
        if captured.is_none() && index == 0 {
            button = button.autofocus();
        }
        list = list.child(button);
    }
    if controllers.is_empty() {
        list = list.child(
            text("No connected controllers. Cancel and reconnect a fixture controller first.")
                .font(SMALL)
                .color(ui.p.warn)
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
            .key("capture-result")
            .w_full()
            .padding(12.0)
            .gap(4.0)
            .radius(10.0)
            .fill(if conflict.is_some() {
                ui.p.warn_bg
            } else {
                ui.p.success_bg
            })
            .border(
                1.0,
                if conflict.is_some() {
                    ui.p.warn
                } else {
                    ui.p.accent.alpha(0.7)
                },
            )
            .child(
                text(format!("Captured: {}", capture.name))
                    .role("status")
                    .font(BODY_MED)
                    .color(ui.p.text),
            )
            .child(text(detail).font(SMALL).color(ui.p.muted).w_full().wrap());
        if let Some(other) = conflict {
            result = result.child(
                text(format!(
                    "Already assigned to {other}. Confirm cannot silently steal it; use Move controller to reassign deliberately."
                ))
                .font(SMALL)
                .color(ui.p.warn)
                .w_full()
                .wrap(),
            );
        }
        dialog = dialog.child(result);
    }

    if let Some(error) = &s.modal_error {
        dialog = dialog.child(
            text(error.clone())
                .key("assignment-error")
                .role("alert")
                .font(SMALL)
                .color(ui.p.danger)
                .w_full()
                .wrap(),
        );
    }

    let has_conflict = captured
        .as_ref()
        .and_then(|c| c.conflict_player.as_ref())
        .is_some_and(|other| other != "Player");

    let mut buttons = row().w_full().justify_end().gap(8.0).child(
        secondary_button("assignment-cancel", "Cancel", ui)
            .on_press(|s: &mut State, tx: &mut Tx| s.cancel_assignment(tx)),
    );
    if has_conflict {
        buttons = buttons
            .child(
                secondary_button("assignment-confirm", "Confirm", ui)
                    .on_press(|s: &mut State, tx: &mut Tx| s.confirm_assignment(false, tx)),
            )
            .child(
                primary_button("assignment-move", "Move controller", ui)
                    .on_press(|s: &mut State, tx: &mut Tx| s.confirm_assignment(true, tx)),
            );
    } else {
        buttons = buttons.child(
            primary_button("assignment-confirm", "Confirm", ui)
                .on_press(|s: &mut State, tx: &mut Tx| s.confirm_assignment(false, tx)),
        );
    }
    dialog = dialog.child(buttons);

    modal_backdrop("assignment-backdrop", ui, dialog)
}
