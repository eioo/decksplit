//! Base-instance picker dialog.

use crate::modals::{dialog_shell, modal_backdrop};
use crate::model::State;
use crate::ui::{BODY, BODY_MED, ID, SMALL, Ui, badge, focusable, secondary_button};
use rune::{El, ScrollSpec, Tx, col, el, row, text};

fn pack_icon(name: &str, ui: &Ui) -> El {
    let initial = name
        .chars()
        .find(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase().to_string())
        .unwrap_or_else(|| "M".into());
    el().size(36.0, 36.0)
        .center()
        .radius(10.0)
        .fill(ui.p.success_bg)
        .border(1.0, ui.p.accent.alpha(0.65))
        .child(text(initial).font(BODY_MED).color(ui.p.focus))
}

pub(super) fn pack_picker(s: &State, ui: &Ui) -> El {
    let mut list = col().key("pack-list").w_full().gap(8.0);

    for pack in &s.lobby.packs {
        let selected = s.lobby.selected_pack.as_deref() == Some(pack.id.as_str());
        let duplicate = s.lobby.packs.iter().filter(|p| p.name == pack.name).count() > 1;
        let key = format!("pick-pack:{}", pack.id);
        let pack_id = pack.id.clone();
        let mut button = focusable(
            key.clone(),
            format!("Select {}, {}", pack.name, pack.minecraft),
            ui,
        )
        .w_full()
        .px(12.0)
        .py(10.0)
        .gap(12.0)
        .center_y()
        .radius(10.0)
        .fill(if selected {
            ui.p.success_bg
        } else {
            ui.p.elevated
        })
        .border(
            if selected { 1.5 } else { 1.0 },
            if selected { ui.p.accent } else { ui.p.border },
        )
        .hover_fill(if selected {
            ui.p.success_bg
        } else {
            ui.p.hover
        })
        .press_fill(ui.p.press)
        .on_press(move |s: &mut State, tx: &mut Tx| s.choose_pack(&pack_id, tx))
        .child(pack_icon(&pack.name, ui))
        .child(
            col()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .gap(1.0)
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(
                            text(pack.name.clone())
                                .font(BODY_MED)
                                .color(ui.p.text)
                                .shrink()
                                .truncate(),
                        )
                        .child(if duplicate {
                            badge("Duplicate name", ui.p.warn, ui.p.warn_bg)
                        } else {
                            badge("Base instance", ui.p.muted, ui.p.surface)
                        }),
                )
                .child(
                    text(format!("{} · {}", pack.minecraft, pack.loader))
                        .font(SMALL)
                        .color(ui.p.muted)
                        .truncate(),
                )
                .child(
                    text(format!("Stable ID: {}", pack.id))
                        .font(ID)
                        .color(ui.p.faint)
                        .truncate(),
                ),
        )
        .child(if selected {
            badge("Selected", ui.p.focus, ui.p.success_bg)
        } else {
            badge("Select", ui.p.muted, ui.p.surface)
        });
        if selected {
            button = button.autofocus();
        }
        list = list.child(button);
    }

    if s.lobby.packs.is_empty() {
        list = list.child(
            text("The fixture catalog is empty. Close this picker and load the sample catalog from the lobby.")
                .font(BODY)
                .color(ui.p.muted)
                .w_full()
                .wrap(),
        );
    }

    let dialog = dialog_shell(
        "pack-dialog",
        "pack-dialog-title",
        "Choose a Minecraft instance",
        620.0,
        "pack-trigger",
        ui,
    )
    .child(
        text("Selection is by stable ID, never by display name. Generated player instances are not listed.")
            .font(SMALL)
            .color(ui.p.muted)
            .w_full()
            .wrap(),
    )
    .child(
        col()
            .w_full()
            .max_h(380.0)
            .scroll(ScrollSpec { stick_bottom: false })
            .child(list),
    )
    .child(
        row()
            .w_full()
            .justify_end()
            .child(
                secondary_button("pack-done", "Done", ui)
                    .on_press(|s: &mut State, tx: &mut Tx| s.close_overlay(tx)),
            ),
    );

    modal_backdrop("pack-backdrop", ui, dialog)
}
