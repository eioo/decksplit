//! Pack selection card.

use crate::model::{Overlay, State};
use crate::ui::{
    BODY_MED, HEADING, ID, LABEL, SMALL, Ui, badge, card, focusable, secondary_button,
    section_title,
};
use rune::{El, col, el, row, text};

fn pack_icon(name: &str, ui: &Ui) -> El {
    let initial = name
        .chars()
        .find(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase().to_string())
        .unwrap_or_else(|| "M".into());
    el().size(40.0, 40.0)
        .center()
        .radius(11.0)
        .fill(ui.p.success_bg)
        .border(1.0, ui.p.accent.alpha(0.65))
        .child(text(initial).font(HEADING).color(ui.p.focus))
}

pub(super) fn pack_card(s: &State, ui: &Ui) -> El {
    let mut card = card("pack-card", ui).child(
        row()
            .w_full()
            .center_y()
            .justify_between()
            .gap(8.0)
            .child(section_title("Minecraft instance", ui))
            .child(badge("Fixture catalog", ui.p.muted, ui.p.elevated)),
    );

    if let Some(pack) = s.lobby.selected_pack() {
        let selector = focusable(
            "pack-trigger",
            format!("Change Minecraft instance, currently {}", pack.name),
            ui,
        )
        .w_full()
        .h(if ui.compact { 58.0 } else { 62.0 })
        .px(12.0)
        .gap(12.0)
        .center_y()
        .radius(12.0)
        .fill(ui.p.elevated)
        .border(1.0, ui.p.border)
        .hover_fill(ui.p.hover)
        .press_fill(ui.p.press)
        .on_press(|s: &mut State| s.open_overlay(Overlay::PackPicker))
        .child(pack_icon(&pack.name, ui))
        .child(
            col()
                .grow(1.0)
                .shrink()
                .gap(1.0)
                .child(
                    text(pack.name.clone())
                        .font(BODY_MED)
                        .color(ui.p.text)
                        .truncate(),
                )
                .child(
                    text(format!("{} · {}", pack.minecraft, pack.loader))
                        .font(SMALL)
                        .color(ui.p.muted)
                        .truncate(),
                ),
        )
        .child(text("Change").font(LABEL).color(ui.p.accent_bright));

        card = card.child(selector).child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(8.0)
                .child(
                    text(format!("Stable ID: {}", pack.id))
                        .font(ID)
                        .color(ui.p.faint)
                        .grow(1.0)
                        .shrink()
                        .truncate(),
                )
                .child(
                    secondary_button("open-prism", "Open Prism", ui)
                        .h(36.0)
                        .px(12.0)
                        .on_press(|s: &mut State| s.open_overlay(Overlay::About)),
                ),
        );
        if pack.controlify == Some(false) {
            card = card.child(
                text("Controlify not detected — in-game controller support may be missing; play is still allowed.")
                    .key("controlify-inline-warning")
                    .role("alert")
                    .font(SMALL)
                    .color(ui.p.warn)
                    .w_full()
                    .wrap(),
            );
        }
    } else {
        card = card
            .child(
                col()
                    .key("no-packs-empty")
                    .w_full()
                    .padding(12.0)
                    .gap(8.0)
                    .radius(12.0)
                    .fill(ui.p.elevated)
                    .child(
                        text("No base Minecraft instance found")
                            .font(BODY_MED)
                            .color(ui.p.text),
                    )
                    .child(
                        text("The fixture catalog is empty. Real Prism discovery arrives in M2; load the sample fixture to preview the lobby.")
                            .font(SMALL)
                            .color(ui.p.muted)
                            .w_full()
                            .wrap(),
                    ),
            )
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .child(
                        secondary_button("load-sample-catalog", "Load sample catalog", ui)
                            .grow(1.0)
                            .on_press(|s: &mut State| s.load_sample_catalog()),
                    )
                    .child(
                        secondary_button("setup-help", "Setup help", ui)
                            .on_press(|s: &mut State| s.open_overlay(Overlay::About)),
                    ),
            );
    }
    card
}
