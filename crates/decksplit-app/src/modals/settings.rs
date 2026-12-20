//! Fixture settings dialog.

use crate::modals::{dialog_shell, modal_backdrop};
use crate::model::State;
use crate::ui::{LABEL, SMALL, Ui, focusable, secondary_button};
use rune::{El, Tx, col, el, row, text};

pub(super) fn settings_modal(s: &State, ui: &Ui) -> El {
    let on = s.lobby.simulate_failure;
    let toggle = focusable(
        "toggle-simulate-failure",
        "Simulate launch failure on next Play",
        ui,
    )
    .role("switch")
    .checked(on)
    .size(48.0, 26.0)
    .radius(13.0)
    .fill(if on { ui.p.danger } else { ui.p.elevated })
    .border(1.0, if on { ui.p.danger } else { ui.p.border })
    .on_press(|s: &mut State| {
        s.lobby.simulate_failure = !s.lobby.simulate_failure;
        let state = if s.lobby.simulate_failure {
            "enabled"
        } else {
            "disabled"
        };
        s.log(format!("Fixture launch failure simulation {state}"));
    })
    .child(
        el().absolute(if on { 24.0 } else { 2.0 }, 2.0)
            .size(22.0, 22.0)
            .radius(11.0)
            .fill(ui.p.text),
    );

    let dialog = dialog_shell(
        "settings-dialog",
        "settings-dialog-title",
        "Settings",
        620.0,
        "open-settings",
        ui,
    )
    .child(
        col()
            .w_full()
            .padding(12.0)
            .gap(8.0)
            .radius(10.0)
            .fill(ui.p.elevated)
            .border(1.0, ui.p.border)
            .child(
                row()
                    .w_full()
                    .center_y()
                    .justify_between()
                    .gap(12.0)
                    .child(
                        col()
                            .grow(1.0)
                            .shrink()
                            .gap(2.0)
                            .child(
                                text("Simulate launch failure on next Play")
                                    .font(LABEL)
                                    .color(ui.p.text),
                            )
                            .child(
                                text("Fixture control: Play records a simulated failed startup instead of a running session. Nothing ever launches.")
                                    .font(SMALL)
                                    .color(ui.p.muted)
                                    .wrap(),
                            ),
                    )
                    .child(toggle),
            ),
    )
    .child(
        row()
            .w_full()
            .center_y()
            .justify_between()
            .gap(10.0)
            .child(
                col()
                    .grow(1.0)
                    .shrink()
                    .gap(2.0)
                    .child(text("Reset fixture state").font(LABEL).color(ui.p.text))
                    .child(
                        text("Restores the default fixture packs, players, layout, server, overlays and simulated failure flag.")
                            .font(SMALL)
                            .color(ui.p.muted)
                            .wrap(),
                    ),
            )
            .child(
                secondary_button("reset-fixture", "Reset fixture", ui)
                    .on_press(|s: &mut State, tx: &mut Tx| s.reset_fixture(tx)),
            ),
    )
    .child(
        text("M1 has no persisted settings and no filesystem root override yet. Native preferences, Prism root selection and the settings editor arrive in M2/M6.")
            .font(SMALL)
            .color(ui.p.faint)
            .w_full()
            .wrap(),
    )
    .child(
        row()
            .w_full()
            .justify_end()
            .child(
                secondary_button("settings-done", "Done", ui)
                    .on_press(|s: &mut State, tx: &mut Tx| s.close_overlay(tx)),
            ),
    );

    modal_backdrop("settings-backdrop", ui, dialog)
}
