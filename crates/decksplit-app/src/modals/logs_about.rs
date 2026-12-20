//! Fixture event log and About dialogs.

use crate::modals::{dialog_shell, modal_backdrop};
use crate::model::State;
use crate::ui::{BODY, BODY_MED, CAPTION, MONO, Ui, secondary_button};
use rune::{El, ScrollSpec, Tx, col, row, text};

pub(super) fn logs_modal(s: &State, ui: &Ui) -> El {
    let mut entries = col().key("log-list").w_full().gap(6.0);
    if s.events.is_empty() {
        entries = entries.child(
            text("No fixture events recorded yet.")
                .font(BODY)
                .color(ui.p.text_secondary),
        );
    }
    for (index, event) in s.events.iter().enumerate() {
        entries = entries.child(
            row()
                .key(format!("log-{index}"))
                .w_full()
                .items_start()
                .gap(8.0)
                .child(
                    text(format!("{:02}", index + 1))
                        .font(MONO)
                        .color(ui.p.text_muted),
                )
                .child(
                    text(event.clone())
                        .font(CAPTION)
                        .color(ui.p.text_primary)
                        .grow(1.0)
                        .shrink()
                        .wrap(),
                ),
        );
    }

    let dialog = dialog_shell(
        "logs-dialog",
        "logs-dialog-title",
        "Logs",
        640.0,
        s.modal_opener(),
        "dialog.logs.close",
        "Close",
        ui,
    )
    .child(
        text("In-memory fixture event log. No process logs, device data or account data are read or written.")
            .font(CAPTION)
            .color(ui.p.text_secondary)
            .wrap(),
    )
    .child(
        col()
            .w_full()
            .max_h(if ui.compact() { 240.0 } else { 360.0 })
            .padding(14.0)
            .radius(10.0)
            .fill(ui.p.surface_raised)
            .border(1.0, ui.p.separator)
            .scroll(ScrollSpec::stick_bottom())
            .child(entries),
    )
    .child(
        row()
            .w_full()
            .justify_between()
            .gap(8.0)
            .child(
                secondary_button("dialog.logs.clear", "Clear log", ui)
                    .on_press(|s: &mut State| {
                        s.events.clear();
                        s.events.push("Log cleared.".into());
                    }),
            )
            .child(
                secondary_button("dialog.logs.done", "Done", ui)
                    .on_press(|s: &mut State, tx: &mut Tx| s.close_overlay(tx)),
            ),
    );

    modal_backdrop("logs-backdrop", ui, dialog)
}

pub(super) fn about_modal(s: &State, ui: &Ui) -> El {
    let info_row = |label: &str, value: &str, ui: &Ui| {
        row()
            .w_full()
            .items_start()
            .gap(10.0)
            .child(
                text(label.to_string())
                    .font(CAPTION)
                    .color(ui.p.text_muted)
                    .w(112.0)
                    .shrink(),
            )
            .child(
                text(value.to_string())
                    .font(CAPTION)
                    .color(ui.p.text_primary)
                    .grow(1.0)
                    .shrink()
                    .wrap(),
            )
    };

    let dialog = dialog_shell(
        "about-dialog",
        "about-dialog-title",
        "About DeckSplit",
        620.0,
        s.modal_opener(),
        "dialog.about.close",
        "Close",
        ui,
    )
    .child(
        text("An original native Rust + Rune lobby for local Minecraft Java split-screen on Steam Deck. M1.5 is a deterministic fixture UI preview, not a launcher for real sessions yet.")
            .font(BODY_MED)
            .color(ui.p.text_primary)
            .w_full()
            .wrap(),
    )
    .child(
        col()
            .w_full()
            .padding(14.0)
            .gap(8.0)
            .radius(10.0)
            .fill(ui.p.surface_raised)
            .border(1.0, ui.p.separator)
            .child(info_row(
                "Milestone",
                "M1.5 — neutral console lobby redesign with fixture-only actions",
                ui,
            ))
            .child(info_row(
                "GUI toolkit",
                "Rune, pinned git rev 711cf8162f4dd167c7c3a6d05b51ddc24c245e5d",
                ui,
            ))
            .child(info_row(
                "State / tests",
                "decksplit-core pure reducer, validation, geometry and deterministic fixtures",
                ui,
            ))
            .child(info_row(
                "Prism",
                "No Prism executable or catalog is read. Open Prism only explains the simulation; real read-only discovery arrives in M2.",
                ui,
            ))
            .child(info_row(
                "Runtime",
                "No Gamescope, Bubblewrap, input masking or Minecraft process is started (runtime work is M4/M5).",
                ui,
            ))
            .child(info_row(
                "Attribution",
                "Rune and PartyDeck are MIT-licensed reference projects. See THIRD_PARTY_NOTICES.md for notices and provenance.",
                ui,
            )),
    )
    .child(
        row().w_full().justify_end().child(
            secondary_button("dialog.about.done", "Done", ui)
                .on_press(|s: &mut State, tx: &mut Tx| s.close_overlay(tx)),
        ),
    );

    modal_backdrop("about-backdrop", ui, dialog)
}
