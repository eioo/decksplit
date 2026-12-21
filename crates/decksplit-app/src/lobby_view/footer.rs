//! Sticky footer: readiness, relevant warning/blocker, Details and one dominant Play action.

use crate::labels::fatal_validation_summary;
use crate::model::{Overlay, State};
use crate::theme::icons;
use crate::ui::{BUTTON, BUTTON_SMALL, CAPTION, PRIMARY_LABEL, Ui, focusable, icon};
use rune::{Color, El, Tx, col, el, row, text};

fn details_button(ui: &Ui) -> El {
    focusable("preflight.details", "Open readiness details", ui)
        .h(if ui.comfortable() { 44.0 } else { 40.0 })
        .px(12.0)
        .gap(7.0)
        .center_y()
        .radius(10.0)
        .fill(Color::TRANSPARENT)
        .border(1.0, Color::TRANSPARENT)
        .hover_fill(ui.p.surface_hover)
        .press_fill(ui.p.surface_pressed)
        .on_press(|s: &mut State| s.open_overlay(Overlay::Issues))
        .child(icon(&icons::INFO, 18.0, ui.p.text_secondary))
        .child(text("Details").font(BUTTON_SMALL).color(ui.p.text_primary))
}

fn play_button(s: &State, ready: bool, first_blocker: &str, ui: &Ui) -> El {
    let height = if ui.comfortable() { 58.0 } else { 52.0 };
    let live = s.catalog.mode == crate::catalog::CatalogMode::Live;
    let label = if live {
        "Play Minecraft"
    } else {
        "Simulate Minecraft"
    };
    let accessible = if live {
        "Play Minecraft in isolated split-screen slots"
    } else {
        "Simulate Minecraft — fixture simulation only"
    };
    if ready {
        let label_font = if ui.compact() { BUTTON } else { PRIMARY_LABEL };
        let min_w = if ui.comfortable() {
            268.0
        } else if ui.compact() {
            224.0
        } else {
            236.0
        };
        focusable("play", accessible, ui)
            .h(height)
            .min_w(min_w)
            .px(if ui.compact() { 16.0 } else { 22.0 })
            .gap(if ui.compact() { 8.0 } else { 10.0 })
            .center()
            .radius(12.0)
            .fill(ui.p.action)
            .border(1.0, ui.p.action)
            .hover_fill(ui.p.action_hover)
            .press_fill(ui.p.action)
            .on_press(|s: &mut State, tx: &mut Tx| s.play(tx))
            .child(icon(
                &icons::PLAY,
                if ui.compact() { 18.0 } else { 20.0 },
                ui.p.on_action,
            ))
            .child(text(label).font(label_font).color(ui.p.on_action))
    } else {
        let min_w = if ui.comfortable() {
            268.0
        } else if ui.compact() {
            224.0
        } else {
            236.0
        };
        el().key("play")
            .role("button")
            .label(format!("{label} — unavailable: {first_blocker}"))
            .disabled(true)
            .aria_disabled(true)
            .focusable(false)
            .h(height)
            .min_w(min_w)
            .px(if ui.compact() { 16.0 } else { 22.0 })
            .gap(if ui.compact() { 8.0 } else { 10.0 })
            .center()
            .radius(12.0)
            .fill(ui.p.surface_raised)
            .border(1.0, ui.p.separator)
            .child(icon(
                &icons::PLAY,
                if ui.compact() { 18.0 } else { 20.0 },
                ui.p.text_disabled,
            ))
            .child(
                text(label)
                    .font(if ui.compact() { BUTTON } else { PRIMARY_LABEL })
                    .color(ui.p.text_disabled),
            )
    }
}

pub fn footer(s: &State, ui: &Ui) -> El {
    let (blockers, warnings, diagnostics) = fatal_validation_summary(s);
    let ready = blockers.is_empty();
    let active = s.lobby.active_slot_count();
    let layout_label = crate::labels::resolved_layout_label(s.lobby.layout, active);
    let has_issues = !blockers.is_empty() || !warnings.is_empty() || !diagnostics.is_empty();
    let live = s.catalog.mode == crate::catalog::CatalogMode::Live;

    let main_line = if ready {
        row()
            .key("footer-status")
            .role("status")
            .gap(8.0)
            .center_y()
            .child(icon(&icons::CHECK, 20.0, ui.p.success))
            .child(
                text(if live {
                    "Ready to play"
                } else {
                    "Ready to simulate"
                })
                .font(BUTTON_SMALL)
                .color(ui.p.text_primary),
            )
    } else {
        row()
            .key("footer-status")
            .role("alert")
            .gap(8.0)
            .center_y()
            .shrink()
            .min_w(0.0)
            .child(icon(&icons::ERROR, 20.0, ui.p.error))
            .child(
                text(blockers[0].clone())
                    .font(BUTTON_SMALL)
                    .color(ui.p.text_primary)
                    .grow(1.0)
                    .shrink()
                    .truncate(),
            )
    };

    let keyboard_hint = "Tab / arrows move · Enter select · Esc back";
    let controller_hint = if s.controllers.live() && s.controllers.connected > 0 {
        "D-pad / left stick move · A select · B back · X refresh · Start assign · "
    } else {
        ""
    };
    let controls_hint = format!("{controller_hint}{keyboard_hint}");
    let mut status_col = col()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(2.0)
        .child(main_line);
    if ready {
        if let Some(warning) = warnings.first() {
            status_col = status_col.child(
                row()
                    .w_full()
                    .gap(6.0)
                    .center_y()
                    .child(icon(&icons::WARNING, 15.0, ui.p.warning))
                    .child(
                        text(warning.clone())
                            .key("footer-warning")
                            .font(CAPTION)
                            .color(ui.p.warning)
                            .grow(1.0)
                            .shrink()
                            .truncate(),
                    ),
            );
            if ui.comfortable() {
                status_col = status_col.child(
                    text(controls_hint.clone())
                        .key("footer-controls-hint")
                        .font(CAPTION)
                        .color(ui.p.text_muted)
                        .truncate(),
                );
            }
        } else {
            let hint = if ui.compact() {
                format!(
                    "{active} player{} · {layout_label}",
                    if active == 1 { "" } else { "s" }
                )
            } else {
                format!(
                    "{active} player{} · {layout_label} · {controls_hint}",
                    if active == 1 { "" } else { "s" }
                )
            };
            status_col = status_col.child(
                text(hint)
                    .key("footer-controls-hint")
                    .font(CAPTION)
                    .color(ui.p.text_secondary)
                    .truncate(),
            );
        }
    } else {
        status_col = status_col.child(
            text(format!(
                "{} blocker(s) · {} warning(s) · Play disabled",
                blockers.len(),
                warnings.len()
            ))
            .font(CAPTION)
            .color(ui.p.text_secondary)
            .truncate(),
        );
    }

    let mut controls = row().gap(8.0).center_y().shrink();
    if has_issues {
        controls = controls.child(details_button(ui));
    }
    controls = controls.child(play_button(
        s,
        ready,
        blockers.first().map(String::as_str).unwrap_or(""),
        ui,
    ));

    let inner = col()
        .w(ui.content_width())
        .gap(if ui.comfortable() { 10.0 } else { 8.0 })
        .child(el().w_full().h(1.0).fill(ui.p.separator))
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(12.0)
                .child(status_col)
                .child(controls),
        );

    row()
        .key("footer")
        .w_full()
        .shrink()
        .pb(if ui.comfortable() { 14.0 } else { 10.0 })
        .pt(if ui.comfortable() { 8.0 } else { 6.0 })
        .justify_center()
        .child(inner)
}
