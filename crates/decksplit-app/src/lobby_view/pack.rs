//! One wide modpack strip: fixture icon, title/metadata and separate actions.

use crate::model::{Overlay, State};
use crate::theme::icons;
use crate::ui::{BODY, BODY_MED, BUTTON_SMALL, PACK_TITLE, Ui, focusable, icon, pack_icon};
use rune::{El, Tx, col, row, text};

fn action_button(key: &str, label: &str, icon_def: Option<&'static rune::Icon>, ui: &Ui) -> El {
    let mut button = focusable(key, label, ui)
        .h(if ui.comfortable() { 46.0 } else { 42.0 })
        .px(if ui.compact() { 10.0 } else { 14.0 })
        .gap(7.0)
        .center_y()
        .radius(10.0)
        .fill(ui.p.surface_raised)
        .border(1.0, ui.p.border_subtle)
        .hover_fill(ui.p.surface_hover)
        .press_fill(ui.p.surface_pressed);
    if let Some(def) = icon_def {
        button = button.child(icon(def, 18.0, ui.p.text_secondary));
    }
    button.child(
        text(label.to_string())
            .font(BUTTON_SMALL)
            .color(ui.p.text_primary),
    )
}

pub fn pack_strip(s: &State, ui: &Ui) -> El {
    let icon_size = if ui.comfortable() { 56.0 } else { 46.0 };
    let (title, subtitle) = match s.lobby.selected_pack() {
        Some(pack) => (pack.name.clone(), pack.subtitle()),
        None => (
            "Choose a modpack".into(),
            "No base instance selected".to_string(),
        ),
    };
    let icon_name = s
        .lobby
        .selected_pack()
        .map(|p| p.name.as_str())
        .unwrap_or("Minecraft");

    let mut actions = row().gap(8.0).center_y().shrink();
    if s.lobby.selected_pack().is_some() {
        actions = actions
            .child(
                action_button("pack.open_prism", "Open Prism", Some(&icons::INFO), ui)
                    .on_press(|s: &mut State| s.open_overlay(Overlay::OpenPrism)),
            )
            .child(
                action_button("pack.change", "Change", Some(&icons::CHEVRON_DOWN), ui)
                    .on_press(|s: &mut State| s.open_overlay(Overlay::PackPicker)),
            );
    } else {
        actions = actions
            .child(
                action_button("pack.load_sample", "Load sample", None, ui)
                    .on_press(|s: &mut State| s.load_sample_catalog()),
            )
            .child(
                action_button("pack.change", "Choose modpack", None, ui)
                    .on_press(|s: &mut State| s.open_overlay(Overlay::PackPicker)),
            );
    }

    let meta = col()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(2.0)
        .child(
            text(title)
                .key("pack-title")
                .font(PACK_TITLE)
                .color(ui.p.text_primary)
                .truncate(),
        )
        .child(
            text(subtitle)
                .key("pack-subtitle")
                .font(if ui.compact() { BUTTON_SMALL } else { BODY })
                .color(ui.p.text_secondary)
                .truncate(),
        );

    row()
        .key("pack-strip")
        .w_full()
        .shrink()
        .min_h(if ui.comfortable() { 88.0 } else { 74.0 })
        .px(if ui.comfortable() { 18.0 } else { 14.0 })
        .py(if ui.comfortable() { 14.0 } else { 10.0 })
        .gap(14.0)
        .center_y()
        .justify_between()
        .radius(14.0)
        .fill(ui.p.surface)
        .border(1.0, ui.p.separator)
        .child(
            row()
                .gap(14.0)
                .center_y()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .child(pack_icon(icon_name, ui, icon_size))
                .child(meta),
        )
        .child(actions)
}

/// Small fixture-only informational dialog used by the Open Prism action.
pub fn open_prism_modal(s: &State, ui: &Ui) -> El {
    use crate::modals::{dialog_shell, modal_backdrop};
    use crate::ui::secondary_button;
    let pack = s
        .lobby
        .selected_pack()
        .map(|p| p.name.clone())
        .unwrap_or_else(|| "Minecraft".into());
    let dialog = dialog_shell(
        "open-prism-dialog",
        "open-prism-title",
        "Open Prism",
        520.0,
        s.modal_opener(),
        "dialog.open_prism.close",
        "Close",
        ui,
    )
    .child(
        text(format!(
            "Prism Launcher was not opened. {pack} is selected in the deterministic fixture catalog only."
        ))
        .font(BODY_MED)
        .color(ui.p.text_primary)
        .w_full()
        .wrap(),
    )
    .child(
        text("Real read-only Prism discovery and the external Open Prism action arrive in M2. This M1.5 build never starts Prism, Minecraft or any other process.")
            .font(BODY)
            .color(ui.p.text_secondary)
            .w_full()
            .wrap(),
    )
    .child(
        row().w_full().justify_end().child(
            secondary_button("dialog.open_prism.done", "Done", ui)
                .on_press(|s: &mut State, tx: &mut Tx| s.close_overlay(tx)),
        ),
    );
    modal_backdrop("open-prism-backdrop", ui, dialog)
}
