//! Settings entry menu plus fixture settings dialog (logs/about live behind the menu).

use crate::catalog::CatalogTone;
use crate::modals::controllers_card::controllers_card;
use crate::modals::{dialog_shell, modal_backdrop};
use crate::model::{Overlay, State};
use crate::theme::icons;
use crate::ui::{
    BODY_MED, CAPTION, CAPTION_MED, LABEL, MONO, Ui, focusable, icon, secondary_button,
};
use rune::{El, ScrollSpec, Tx, col, el, row, text};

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
                "Prism catalog, native preferences and fixture tools",
                &icons::GEAR,
                Overlay::Settings,
                true,
                ui,
            ))
            .child(menu_item(
                "dialog.settings_menu.logs",
                "Logs",
                "In-memory fixture and catalog event log",
                &icons::LOGS,
                Overlay::Logs,
                false,
                ui,
            ))
            .child(menu_item(
                "dialog.settings_menu.about",
                "About DeckSplit",
                "M5 milestone, toolkit pin and safety notes",
                &icons::INFO,
                Overlay::About,
                false,
                ui,
            )),
    );
    modal_backdrop("settings-menu-backdrop", ui, dialog)
}

fn catalog_settings_card(s: &State, ui: &Ui) -> El {
    let catalog = &s.catalog;
    let tone_color = match catalog.tone() {
        CatalogTone::Neutral => ui.p.text_secondary,
        CatalogTone::Success => ui.p.success,
        CatalogTone::Warning => ui.p.warning,
        CatalogTone::Error => ui.p.error,
    };
    let mut card = col()
        .key("settings-catalog")
        .w_full()
        .padding(14.0)
        .gap(6.0)
        .radius(12.0)
        .fill(ui.p.surface_raised)
        .border(1.0, ui.p.separator)
        .child(
            text("Prism catalog & native preferences")
                .font(LABEL)
                .color(ui.p.text_secondary),
        )
        .child(
            text(catalog.status_headline(s.lobby.packs.len()))
                .key("settings-catalog-summary")
                .font(CAPTION_MED)
                .color(tone_color)
                .w_full()
                .wrap(),
        )
        .child(
            text(format!(
                "Root: {} · source: {}",
                catalog.root.display(),
                catalog.root_source
            ))
            .key("settings-catalog-root")
            .font(MONO)
            .color(ui.p.text_secondary)
            .w_full()
            .wrap(),
        )
        .child(
            text(format!("Preferences: {}", catalog.prefs_status_label()))
                .key("settings-prefs")
                .font(CAPTION)
                .color(if catalog.prefs_error.is_some() {
                    ui.p.warning
                } else {
                    ui.p.text_muted
                })
                .w_full()
                .wrap(),
        );
    if let Some(stale) = &catalog.stale_note {
        card = card.child(
            text(stale.clone())
                .key("settings-catalog-stale")
                .font(CAPTION)
                .color(ui.p.warning)
                .w_full()
                .wrap(),
        );
    }
    if !catalog.issues.is_empty() {
        card = card.child(
            text(format!("Issue: {}", catalog.issues[0].diagnostic()))
                .key("settings-catalog-issues")
                .font(CAPTION)
                .color(ui.p.warning)
                .w_full()
                .wrap(),
        );
    }
    if let Some(progress) = catalog.install_progress_label() {
        card = card.child(
            text(progress)
                .key("settings-catalog-install-progress")
                .font(CAPTION)
                .color(ui.p.text_secondary)
                .w_full()
                .wrap(),
        );
    }
    let mut buttons = row().w_full().gap(8.0);
    if let Some(label) = catalog.install_action_label() {
        buttons = buttons.child(
            secondary_button("dialog.settings.install_prism", label, ui)
                .on_press(|s: &mut State, tx: &mut Tx| s.start_prism_install_action(tx)),
        );
    }
    card.child(
        buttons
            .child(
                secondary_button("dialog.settings.refresh", "Refresh catalog", ui)
                    .on_press(|s: &mut State, tx: &mut Tx| s.refresh_catalog_action(tx)),
            )
            .child(
                secondary_button("dialog.settings.open_prism", "Open Prism", ui)
                    .on_press(|s: &mut State, tx: &mut Tx| s.open_prism_action(tx)),
            ),
    )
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

    let tools_label = text("Fixture tools").font(LABEL).color(ui.p.text_secondary);
    let tools_card = col()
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
                            text(if s.controllers.live() {
                                "Rescan controllers now"
                            } else {
                                "Reconnect offline fixture controllers"
                            })
                                .font(BODY_MED)
                                .color(ui.p.text_primary),
                        )
                        .child(
                            text(if s.controllers.live() {
                                "Ask the background worker to refresh its read-only controller snapshot. Hotplug is also detected automatically; no input is grabbed."
                            } else {
                                "Simulated hotplug: reconnects fixture controllers that are currently offline. No device access."
                            })
                                .font(CAPTION)
                                .color(ui.p.text_secondary)
                                .wrap(),
                        ),
                )
                .child(
                    secondary_button(
                        "dialog.settings.reconnect",
                        if s.controllers.live() {
                            "Rescan"
                        } else {
                            "Reconnect"
                        },
                        ui,
                    )
                    .on_press(|s: &mut State, tx: &mut Tx| s.reconnect_fixture_controllers(tx)),
                ),
        );
    let mut tools_card = tools_card;
    if !s.controllers.live() {
        tools_card = tools_card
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
            );
    }

    let live_ui = s.catalog.live_ui();
    let note = if live_ui {
        "Native preferences (players, opaque controller fingerprints and friendly labels) are stored in decksplit-native.json (schema 1), separate from legacy decksplit-v4.json; invalid or newer-schema files are reported and never overwritten. No Minecraft launch occurs."
    } else {
        "Fixture mode never reads or writes native preferences and never accesses real devices. Live mode stores decksplit-native.json separately from legacy v4 state; Play prepares isolated slots through the maintained bridge in live mode and remains a fixture simulation in fixture/synthetic scenes."
    };
    let note_el = text(note)
        .font(CAPTION)
        .color(ui.p.text_muted)
        .w_full()
        .wrap();
    let mut dialog = dialog_shell(
        "settings-dialog",
        "settings-dialog-title",
        "Settings",
        620.0,
        s.modal_opener(),
        "dialog.settings.close",
        "Close",
        ui,
    );
    if live_ui {
        let mut content = col()
            .w_full()
            .gap(12.0)
            .child(controllers_card(s, ui))
            .child(catalog_settings_card(s, ui));
        content = content.child(tools_label).child(tools_card).child(note_el);
        dialog = dialog.child(
            col()
                .key("settings-body-scroll")
                .w_full()
                .max_h(if ui.compact() { 330.0 } else { 500.0 })
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(content),
        );
    } else {
        let content = col()
            .w_full()
            .gap(12.0)
            .child(controllers_card(s, ui))
            .child(tools_label)
            .child(tools_card)
            .child(note_el);
        dialog = dialog.child(
            col()
                .key("settings-body-scroll")
                .w_full()
                .max_h(if ui.compact() { 330.0 } else { 500.0 })
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(content),
        );
    }
    let dialog = dialog.child(
        row().w_full().justify_end().child(
            secondary_button("dialog.settings.done", "Done", ui)
                .on_press(|s: &mut State, tx: &mut Tx| s.close_overlay(tx)),
        ),
    );
    modal_backdrop("settings-backdrop", ui, dialog)
}
