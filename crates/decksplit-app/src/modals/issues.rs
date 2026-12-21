//! Readiness details: ordered blockers, warnings and resolved diagnostics.

use decksplit_core::geometry::compute_layout;

use crate::labels::fatal_validation_summary;
use crate::modals::{dialog_shell, modal_backdrop};
use crate::model::State;
use crate::theme::icons;
use crate::ui::{CAPTION, CAPTION_MED, LABEL, MONO, Ui, icon, secondary_button};
use rune::{El, ScrollSpec, Tx, col, row, text};

fn issue_row(
    index: usize,
    icon_def: &'static rune::Icon,
    color: rune::Color,
    text_value: &str,
    ui: &Ui,
) -> El {
    row()
        .key(format!("issue-row-{index}"))
        .w_full()
        .items_start()
        .gap(8.0)
        .child(el_icon(icon_def, color))
        .child(
            text(text_value.to_string())
                .font(CAPTION)
                .color(ui.p.text_primary)
                .grow(1.0)
                .shrink()
                .wrap(),
        )
}

fn el_icon(icon_def: &'static rune::Icon, color: rune::Color) -> El {
    icon(icon_def, 18.0, color)
}

pub(super) fn issues_modal(s: &State, ui: &Ui) -> El {
    let (blockers, warnings, diagnostics) = fatal_validation_summary(s);
    let mut body = col().key("issues-list").w_full().gap(10.0);
    if blockers.is_empty() && warnings.is_empty() && diagnostics.is_empty() {
        body = body.child(
            text("No blockers or warnings. Fixture Play validates again before simulating.")
                .font(CAPTION)
                .color(ui.p.text_secondary)
                .wrap(),
        );
    }
    for (index, blocker) in blockers.iter().enumerate() {
        body = body.child(issue_row(index, &icons::ERROR, ui.p.error, blocker, ui));
    }
    for (index, warning) in warnings.iter().enumerate() {
        body = body.child(issue_row(
            100 + index,
            &icons::WARNING,
            ui.p.warning,
            warning,
            ui,
        ));
    }
    if !diagnostics.is_empty() {
        body = body.child(
            text("Diagnostics")
                .font(CAPTION_MED)
                .color(ui.p.text_secondary),
        );
        for (index, diagnostic) in diagnostics.iter().enumerate() {
            body = body.child(
                row()
                    .key(format!("diagnostic-row-{index}"))
                    .w_full()
                    .items_start()
                    .gap(8.0)
                    .child(icon(&icons::INFO, 18.0, ui.p.text_muted))
                    .child(
                        text(diagnostic.clone())
                            .font(CAPTION)
                            .color(ui.p.text_secondary)
                            .grow(1.0)
                            .shrink()
                            .wrap(),
                    ),
            );
        }
    }

    let slots = s.lobby.active_slot_count();
    let rects = if slots > 0 {
        compute_layout(1280, 800, slots, s.lobby.layout.resolve(slots))
    } else {
        Vec::new()
    };
    let geometry = if rects.is_empty() {
        "No active output slots".to_string()
    } else {
        rects
            .iter()
            .enumerate()
            .map(|(i, r)| format!("slot {}: {}×{} at {},{}", i + 1, r.w, r.h, r.x, r.y))
            .collect::<Vec<_>>()
            .join(" · ")
    };
    let selected_id = s
        .lobby
        .selected_pack()
        .map(|p| p.id.as_str())
        .unwrap_or("none");
    let summary = format!(
        "{} blocker(s) · {} warning(s) · {} resolved diagnostic(s)",
        blockers.len(),
        warnings.len(),
        diagnostics.len()
    );

    let mut details = col()
        .w_full()
        .padding(12.0)
        .gap(4.0)
        .radius(10.0)
        .fill(ui.p.surface_raised)
        .border(1.0, ui.p.separator)
        .child(
            text("Technical details")
                .font(LABEL)
                .color(ui.p.text_secondary),
        )
        .child(
            text(format!("Output reference: 1280×800 · {geometry}"))
                .key("issues-geometry")
                .font(MONO)
                .color(ui.p.text_secondary)
                .w_full()
                .wrap(),
        )
        .child(
            text(format!("Selected pack stable ID: {selected_id}"))
                .key("issues-pack-id")
                .font(MONO)
                .color(ui.p.text_muted)
                .w_full()
                .wrap(),
        );
    if s.catalog.live_ui() {
        details = details
            .child(
                text(format!(
                    "Catalog root: {} (source: {})",
                    s.catalog.root.display(),
                    s.catalog.root_source
                ))
                .key("issues-catalog-root")
                .font(MONO)
                .color(ui.p.text_secondary)
                .w_full()
                .wrap(),
            )
            .child(
                text(format!(
                    "Catalog status: {}",
                    s.catalog.status_headline(s.lobby.packs.len())
                ))
                .key("issues-catalog-status")
                .font(MONO)
                .color(ui.p.text_secondary)
                .w_full()
                .wrap(),
            )
            .child(
                text(format!(
                    "Native preferences: {}",
                    s.catalog.prefs_status_label()
                ))
                .key("issues-prefs")
                .font(MONO)
                .color(ui.p.text_muted)
                .w_full()
                .wrap(),
            )
            .child(
                text(format!(
                    "Controllers: {} · {} connected · {} remembered · {} ignored virtual",
                    s.controllers.source.label(),
                    s.controllers.connected,
                    s.lobby
                        .bindings
                        .iter()
                        .filter(|binding| binding.persistent)
                        .count(),
                    s.controllers.ignored_virtual
                ))
                .key("issues-controllers")
                .font(MONO)
                .color(ui.p.text_secondary)
                .w_full()
                .wrap(),
            );
    }
    let note = if s.catalog.live_ui() {
        "Catalog scans and controller discovery are read-only and never grab input. Fixture Play is simulation-only; live Play prepares isolated slots through the maintained bridge, which may update legacy v4 state and player instances within the managed root."
    } else {
        "Fixture only: validation is the same pure core policy used by Play; no launch, real device capture or Prism access occurs."
    };
    details = details.child(
        text(note)
            .font(CAPTION)
            .color(ui.p.text_muted)
            .w_full()
            .wrap(),
    );

    let dialog =
        dialog_shell(
            "issues-dialog",
            "issues-dialog-title",
            "Readiness details",
            620.0,
            s.modal_opener(),
            "dialog.issues.close",
            "Close",
            ui,
        )
        .child(text(summary).key("issues-summary").font(CAPTION_MED).color(
            if blockers.is_empty() {
                ui.p.text_secondary
            } else {
                ui.p.error
            },
        ))
        .child(
            col()
                .w_full()
                .max_h(if ui.compact() { 240.0 } else { 320.0 })
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(body),
        )
        .child(details)
        .child(
            row().w_full().justify_end().child(
                secondary_button("dialog.issues.done", "Done", ui)
                    .on_press(|s: &mut State, tx: &mut Tx| s.close_overlay(tx)),
            ),
        );
    modal_backdrop("issues-backdrop", ui, dialog)
}
