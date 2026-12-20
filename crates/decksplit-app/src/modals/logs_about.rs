//! Fixture event log and About dialogs.

use crate::modals::{dialog_shell, modal_backdrop};
use crate::model::State;
use crate::ui::{BODY, ID, SMALL, TINY, Ui, badge, secondary_button};
use rune::{El, ScrollSpec, Tx, col, row, text};

pub(super) fn logs_modal(s: &State, ui: &Ui) -> El {
    let mut entries = col().key("log-list").w_full().gap(6.0);
    if s.events.is_empty() {
        entries = entries.child(
            text("No fixture events recorded yet.")
                .font(SMALL)
                .color(ui.p.muted),
        );
    }
    for (index, event) in s.events.iter().enumerate() {
        entries = entries.child(
            row()
                .key(format!("log-{index}"))
                .w_full()
                .items_start()
                .gap(8.0)
                .child(text(format!("{:02}", index + 1)).font(ID).color(ui.p.faint))
                .child(
                    text(event.clone())
                        .font(SMALL)
                        .color(ui.p.text)
                        .grow(1.0)
                        .shrink()
                        .wrap(),
                ),
        );
    }

    let dialog = dialog_shell(
        "logs-dialog",
        "logs-dialog-title",
        "Fixture event log",
        640.0,
        "open-logs",
        ui,
    )
    .child(
        text("In-memory M1 log of fixture actions. No process logs or account data are read or written.")
            .font(SMALL)
            .color(ui.p.muted)
            .wrap(),
    )
    .child(
        col()
            .w_full()
            .max_h(360.0)
            .padding(12.0)
            .radius(10.0)
            .fill(ui.p.bg)
            .border(1.0, ui.p.border)
            .scroll(ScrollSpec::stick_bottom())
            .child(entries),
    )
    .child(
        row()
            .w_full()
            .justify_between()
            .gap(8.0)
            .child(
                secondary_button("clear-log", "Clear log", ui)
                    .on_press(|s: &mut State| {
                        s.events.clear();
                        s.events.push("Log cleared.".into());
                    }),
            )
            .child(
                secondary_button("logs-done", "Done", ui)
                    .on_press(|s: &mut State, tx: &mut Tx| s.close_overlay(tx)),
            ),
    );

    modal_backdrop("logs-backdrop", ui, dialog)
}

pub(super) fn about_modal(ui: &Ui) -> El {
    let row_info = |label: &str, value: &str, ui: &Ui| {
        row()
            .w_full()
            .items_start()
            .gap(10.0)
            .child(
                text(label.to_string())
                    .font(TINY)
                    .color(ui.p.faint)
                    .w(112.0)
                    .shrink(),
            )
            .child(
                text(value.to_string())
                    .font(SMALL)
                    .color(ui.p.text)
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
        "open-prism",
        ui,
    )
    .child(
        row()
            .gap(8.0)
            .child(badge("M1 — fixture lobby", ui.p.focus, ui.p.success_bg))
            .child(badge("No game launch", ui.p.warn, ui.p.warn_bg)),
    )
    .child(
        text("An original native Rust + Rune lobby for local Minecraft Java split-screen on Steam Deck. This milestone is a deterministic UI preview, not a launcher for real sessions yet.")
            .font(BODY)
            .color(ui.p.text)
            .w_full()
            .wrap(),
    )
    .child(
        col()
            .w_full()
            .padding(12.0)
            .gap(8.0)
            .radius(10.0)
            .fill(ui.p.elevated)
            .border(1.0, ui.p.border)
            .child(row_info(
                "GUI toolkit",
                "Rune, pinned git rev 711cf8162f4dd167c7c3a6d05b51ddc24c245e5d",
                ui,
            ))
            .child(row_info(
                "State / tests",
                "decksplit-core pure reducer, validation, geometry and deterministic fixtures",
                ui,
            ))
            .child(row_info(
                "Prism",
                "Open Prism is a placeholder in M1: no Prism executable or catalog is read. Real read-only discovery arrives in M2.",
                ui,
            ))
            .child(row_info(
                "Runtime",
                "No Gamescope, Bubblewrap, input masking or Minecraft process is started in M1 (runtime work is M4/M5).",
                ui,
            ))
            .child(row_info(
                "Attribution",
                "Rune and PartyDeck are MIT-licensed reference projects. See THIRD_PARTY_NOTICES.md for notices and provenance.",
                ui,
            )),
    )
    .child(
        row()
            .w_full()
            .justify_end()
            .child(
                secondary_button("about-done", "Done", ui)
                    .on_press(|s: &mut State, tx: &mut Tx| s.close_overlay(tx)),
            ),
    );

    modal_backdrop("about-backdrop", ui, dialog)
}
