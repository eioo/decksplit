//! Modpack picker dialog: selection by stable BasePackId, IDs shown for duplicates.

use crate::modals::{dialog_shell, modal_backdrop};
use crate::model::State;
use crate::theme::icons;
use crate::ui::{
    BODY, BODY_MED, CAPTION, CAPTION_MED, MONO, Ui, focusable, icon, pack_icon, secondary_button,
};
use rune::{El, ScrollSpec, Tx, col, row, text};

pub(super) fn pack_picker(s: &State, ui: &Ui) -> El {
    let mut list = col().key("pack-list").w_full().gap(8.0);
    for pack in &s.lobby.packs {
        let selected = s.lobby.selected_pack.as_deref() == Some(pack.id.as_str());
        let duplicate = s.lobby.packs.iter().filter(|p| p.name == pack.name).count() > 1;
        let key = format!("dialog.pack_picker.pick:{}", pack.id);
        let pack_id = pack.id.clone();
        let label = if duplicate {
            format!(
                "Select {}, {}, {} (stable ID {})",
                pack.name, pack.minecraft, pack.loader, pack.id
            )
        } else {
            format!("Select {}, {}, {}", pack.name, pack.minecraft, pack.loader)
        };
        let mut button = focusable(key, label, ui)
            .w_full()
            .px(14.0)
            .py(12.0)
            .gap(12.0)
            .center_y()
            .radius(12.0)
            .fill(if selected {
                ui.p.surface_raised
            } else {
                ui.p.surface_raised.alpha(0.55)
            })
            .border(
                if selected { 1.5 } else { 1.0 },
                if selected {
                    ui.p.selection_border
                } else {
                    ui.p.separator
                },
            )
            .hover_fill(ui.p.surface_hover)
            .press_fill(ui.p.surface_pressed)
            .on_press(move |s: &mut State, tx: &mut Tx| s.choose_pack(&pack_id, tx))
            .child(pack_icon(
                &pack.name,
                ui,
                if ui.compact() { 44.0 } else { 48.0 },
            ))
            .child(
                col()
                    .grow(1.0)
                    .shrink()
                    .min_w(0.0)
                    .gap(2.0)
                    .child(
                        text(pack.name.clone())
                            .font(BODY_MED)
                            .color(ui.p.text_primary)
                            .truncate(),
                    )
                    .child(
                        text(format!("{} · {}", pack.minecraft, pack.loader))
                            .font(CAPTION)
                            .color(ui.p.text_secondary)
                            .truncate(),
                    )
                    .child(if duplicate {
                        text(format!("Stable ID: {}", pack.id))
                            .font(MONO)
                            .color(ui.p.text_muted)
                            .truncate()
                    } else {
                        text("Base instance")
                            .font(CAPTION)
                            .color(ui.p.text_muted)
                            .truncate()
                    }),
            )
            .child(if selected {
                row()
                    .gap(6.0)
                    .center_y()
                    .child(icon(&icons::CHECK, 18.0, ui.p.selection_border))
                    .child(
                        text("Selected")
                            .font(CAPTION_MED)
                            .color(ui.p.selection_border),
                    )
            } else {
                row().child(text("Select").font(CAPTION_MED).color(ui.p.text_secondary))
            });
        if selected {
            button = button.autofocus();
        }
        list = list.child(button);
    }

    if s.lobby.packs.is_empty() {
        list = list.child(
            text("The fixture catalog is empty. Close this dialog and load the sample catalog from the pack strip.")
                .font(BODY)
                .color(ui.p.text_secondary)
                .w_full()
                .wrap(),
        );
    }

    let dialog = dialog_shell(
        "pack-dialog",
        "pack-dialog-title",
        "Choose a modpack",
        620.0,
        s.modal_opener(),
        "dialog.pack_picker.close",
        "Close",
        ui,
    )
    .child(
        text("Base instances only; generated player instances are not listed. A duplicate name stays distinguishable by stable ID.")
            .font(CAPTION)
            .color(ui.p.text_secondary)
            .w_full()
            .wrap(),
    )
    .child(
        col()
            .w_full()
            .max_h(if ui.compact() { 280.0 } else { 380.0 })
            .scroll(ScrollSpec { stick_bottom: false })
            .child(list),
    )
    .child(
        row().w_full().justify_end().child(
            secondary_button("dialog.pack_picker.done", "Done", ui)
                .on_press(|s: &mut State, tx: &mut Tx| s.close_overlay(tx)),
        ),
    );

    modal_backdrop("pack-backdrop", ui, dialog)
}
