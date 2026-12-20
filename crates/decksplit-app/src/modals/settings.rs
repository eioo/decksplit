//! Settings entry menu plus fixture settings dialog (logs/about live behind the menu).

use crate::modals::{dialog_shell, modal_backdrop};
use crate::model::{Overlay, State};
use crate::theme::icons;
use crate::ui::{BODY_MED, CAPTION, LABEL, Ui, focusable, icon, secondary_button};
use rune::{El, Tx, col, el, row, text};

fn menu_item(
    key: &str,
    title: &str,
    caption: &str,
    icon_def: &'static rune::Icon,
    overlay: Overlay,
    autofocus: bool,
    ui: &Ui,
) -> El {
    let mut item = focusable(key, format!("Open {title}"), ui)
        .w_full()
        .h(if ui.comfortable() { 58.0 } else { 52.0 })
        .px(14.0)
        .gap(12.0)
        .center_y()
        .radius(12.0)
        .fill(ui.p.surface_raised)
        .border(1.0, ui.p.separator)
        .hover_fill(ui.p.surface_hover)
        .press_fill(ui.p.surface_pressed)
        .on_press(move |s: &mut State| s.open_overlay_from(overlay.clone(), "settings"))
        .child(
            el().size(36.0, 36.0)
                .center()
                .radius(18.0)
                .fill(ui.p.surface)
                .child(icon(icon_def, 18.0, ui.p.text_secondary)),
        )
        .child(
            col()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .gap(1.0)
                .child(
                    text(title.to_string())
                        .font(BODY_MED)
                        .color(ui.p.text_primary),
                )
                .child(
                    text(caption.to_string())
                        .font(CAPTION)
                        .color(ui.p.text_secondary)
                        .truncate(),
                ),
        )
        .child(icon(&icons::CHEVRON_DOWN, 16.0, ui.p.text_muted));
    if autofocus {
        item = item.autofocus();
    }
    item
}

pub(super) fn menu_modal(s: &State, ui: &Ui) -> El {
    let dialog = dialog_shell(
        "settings-menu-dialog",
        "settings-menu-title",
        "Menu",
        500.0,
        s.modal_opener(),
        "dialog.settings_menu.close",
        "Close",
        ui,
    )
    .child(
        text("Choose a lobby screen or tool.")
            .font(CAPTION)
            .color(ui.p.text_secondary),
    )
    .child(
        col()
            .w_full()
            .gap(8.0)
            .child(menu_item(
                "dialog.settings_menu.settings",
                "Settings",
                "Fixture tools, simulation failure and reset",
                &icons::GEAR,
                Overlay::Settings,
                true,
                ui,
            ))
            .child(menu_item(
                "dialog.settings_menu.logs",
                "Logs",
                "In-memory fixture event log",
                &icons::LOGS,
                Overlay::Logs,
                false,
                ui,
            ))
            .child(menu_item(
                "dialog.settings_menu.about",
                "About DeckSplit",
                "M1.5 milestone, toolkit pin and safety notes",
                &icons::INFO,
                Overlay::About,
                false,
                ui,
            )),
    );
    modal_backdrop("settings-menu-backdrop", ui, dialog)
}

pub(super) fn settings_modal(s: &State, ui: &Ui) -> El {
    let on = s.lobby.simulate_failure;
    let toggle = focusable(
        "dialog.settings.toggle_failure",
        "Simulate launch failure on next Play",
        ui,
    )
    .role("switch")
    .checked(on)
    .size(48.0, 26.0)
    .radius(13.0)
    .fill(if on { ui.p.error } else { ui.p.surface_hover })
    .border(1.0, if on { ui.p.error } else { ui.p.separator })
    .on_press(|s: &mut State| s.toggle_simulate_failure())
    .child(
        el().absolute(if on { 24.0 } else { 2.0 }, 2.0)
            .size(22.0, 22.0)
            .radius(11.0)
            .fill(if on {
                ui.p.text_primary
            } else {
                ui.p.text_secondary
            }),
    );

    let dialog = dialog_shell(
        "settings-dialog",
        "settings-dialog-title",
        "Settings",
        620.0,
        s.modal_opener(),
        "dialog.settings.close",
        "Close",
        ui,
    )
    .child(
        text("Fixture tools")
            .font(LABEL)
            .color(ui.p.text_secondary),
    )
    .child(
        col()
            .w_full()
            .padding(14.0)
            .gap(10.0)
            .radius(12.0)
            .fill(ui.p.surface_raised)
            .border(1.0, ui.p.separator)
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
                            .min_w(0.0)
                            .gap(2.0)
                            .child(
                                text("Simulate launch failure on next Play")
                                    .font(BODY_MED)
                                    .color(ui.p.text_primary),
                            )
                            .child(
                                text("Play records a simulated failed startup instead of a running session. Nothing ever launches.")
                                    .font(CAPTION)
                                    .color(ui.p.text_secondary)
                                    .wrap(),
                            ),
                    )
                    .child(toggle),
            )
            .child(el().w_full().h(1.0).fill(ui.p.separator))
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
                            .min_w(0.0)
                            .gap(2.0)
                            .child(
                                text("Reconnect offline fixture controllers")
                                    .font(BODY_MED)
                                    .color(ui.p.text_primary),
                            )
                            .child(
                                text("Simulated hotplug: reconnects fixture controllers that are currently offline. No device access.")
                                    .font(CAPTION)
                                    .color(ui.p.text_secondary)
                                    .wrap(),
                            ),
                    )
                    .child(
                        secondary_button(
                            "dialog.settings.reconnect",
                            "Reconnect",
                            ui,
                        )
                        .on_press(|s: &mut State, tx: &mut Tx| s.reconnect_fixture_controllers(tx)),
                    ),
            )
            .child(el().w_full().h(1.0).fill(ui.p.separator))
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
                            .min_w(0.0)
                            .gap(2.0)
                            .child(
                                text("Reset fixture state")
                                    .font(BODY_MED)
                                    .color(ui.p.text_primary),
                            )
                            .child(
                                text("Restores default fixture packs, players, layout, server, overlays and failure flag.")
                                    .font(CAPTION)
                                    .color(ui.p.text_secondary)
                                    .wrap(),
                            ),
                    )
                    .child(
                        secondary_button("dialog.settings.reset", "Reset fixture", ui)
                            .on_press(|s: &mut State, tx: &mut Tx| s.reset_fixture(tx)),
                    ),
            ),
    )
    .child(
        text("M1.5 has no persisted settings and no filesystem root override. Native preferences and Prism root selection arrive in M2/M6.")
            .font(CAPTION)
            .color(ui.p.text_muted)
            .w_full()
            .wrap(),
    )
    .child(
        row().w_full().justify_end().child(
            secondary_button("dialog.settings.done", "Done", ui)
                .on_press(|s: &mut State, tx: &mut Tx| s.close_overlay(tx)),
        ),
    );
    modal_backdrop("settings-backdrop", ui, dialog)
}
