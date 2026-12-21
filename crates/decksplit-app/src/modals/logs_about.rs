//! Fixture event log and About dialogs.

use crate::modals::{dialog_shell, modal_backdrop};
use crate::model::State;
use crate::ui::{BODY, BODY_MED, CAPTION, MONO, Ui, secondary_button};
use rune::{El, ScrollSpec, Tx, col, row, text};

pub(super) fn logs_modal(s: &State, ui: &Ui) -> El {
    let mut entries = col().key("log-list").w_full().gap(6.0);
    if s.events.is_empty() {
        entries = entries.child(
            text("No fixture or catalog events recorded yet.")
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
        text("In-memory event log for fixture, catalog and controller actions. Opaque controller events are logged without raw serials, MACs or device identifiers; no process, account or secret data is read or written.")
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

    let info_card = col()
        .w_full()
        .padding(14.0)
        .gap(8.0)
        .radius(10.0)
        .fill(ui.p.surface_raised)
        .border(1.0, ui.p.separator)
        .child(info_row(
            "Milestone",
            "M5 — live Prism catalog/controllers, maintained explicit-player bridge and isolated session preparation (hardware validation pending)",
            ui,
        ))
        .child(info_row(
            "GUI toolkit",
            "Rune, pinned git rev 711cf8162f4dd167c7c3a6d05b51ddc24c245e5d",
            ui,
        ))
        .child(info_row(
            "State / tests",
            "decksplit-core pure reducer, validation, geometry, controller navigation and matching; decksplit-prism read-only catalog and native preferences; decksplit-platform read-only sysfs/evdev discovery, hashing and replay fixtures; decksplit-runtime Gamescope/Bubblewrap isolation, owned-group supervision and M5 session plan",
            ui,
        ))
        .child(info_row(
            "Prism",
            "Discovery of PrismLauncher/instances, instance.cfg, mmc-pack.json and safe icons; generated player IDs are hidden using legacy v4 state. Catalog scanning never modifies Prism metadata; live Play delegates explicit-alias preparation and launch to the maintained backend bridge, which keeps legacy v4 state intact.",
            ui,
        ))
        .child(info_row(
            "Open Prism",
            "Launches only the detected portable Prism Launcher executable directly; no Minecraft/Java session is started by Open Prism.",
            ui,
        ))
        .child(info_row(
            "Preferences",
            "decksplit-native.json (schema 1) is written atomically, separately from legacy decksplit-v4.json. Invalid or newer-schema files are reported and never overwritten.",
            ui,
        ))
        .child(info_row(
            "Controllers",
            "Live Linux sysfs discovery and read-only nonblocking evdev input without grabs or permission changes. Virtual/Steam Input duplicates are ignored; serial/unique or port evidence is stored only as opaque local SHA-256 fingerprints. Fixture replay covers hotplug and reorder on the host; physical Deck hardware validation is pending.",
            ui,
        ))
        .child(info_row(
            "Runtime",
            "Live Play builds a Gamescope/Bubblewrap session plan and runs the maintained bridge inside each isolated slot with owned-process-group supervision, cancellation and clean return. Fixture Play remains simulation-only. No device grabs, permission changes or global key injection are used; physical Gamescope/Deck/Bridge validation is pending.",
            ui,
        ))
        .child(info_row(
            "Attribution",
            "Rune and PartyDeck are MIT-licensed reference projects. See THIRD_PARTY_NOTICES.md for notices and provenance.",
            ui,
        ));
    let info_scroll = col()
        .key("about-details-scroll")
        .w_full()
        .max_h(if ui.compact() { 270.0 } else { 430.0 })
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(info_card);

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
        text("An original native Rust + Rune lobby for local Minecraft Java split-screen on Steam Deck. It discovers the managed Prism catalog and controllers, remembers opaque controller assignments in native preferences, and prepares isolated explicit-player sessions through the maintained bridge; fixture Play remains simulated and physical hardware validation is pending.")
            .font(BODY_MED)
            .color(ui.p.text_primary)
            .w_full()
            .wrap(),
    )
    .child(info_scroll)
    .child(
        row().w_full().justify_end().child(
            secondary_button("dialog.about.done", "Done", ui)
                .on_press(|s: &mut State, tx: &mut Tx| s.close_overlay(tx)),
        ),
    );

    modal_backdrop("about-backdrop", ui, dialog)
}
