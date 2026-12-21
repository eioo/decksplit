//! Modpack picker dialog: selection by stable BasePackId, IDs shown for duplicates.

use crate::catalog::CatalogStatus;
use crate::modals::{dialog_shell, modal_backdrop};
use crate::model::State;
use crate::theme::icons;
use crate::ui::{
    BODY, BODY_MED, CAPTION, CAPTION_MED, MONO, Ui, focusable, icon, pack_icon, secondary_button,
};
use rune::{El, ScrollSpec, Tx, col, row, text};

fn catalog_panel(s: &State, ui: &Ui) -> El {
    let catalog = &s.catalog;
    let color = match catalog.tone() {
        crate::catalog::CatalogTone::Neutral => ui.p.text_secondary,
        crate::catalog::CatalogTone::Success => ui.p.success,
        crate::catalog::CatalogTone::Warning => ui.p.warning,
        crate::catalog::CatalogTone::Error => ui.p.error,
    };
    let mut summary_col = col()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(1.0)
        .child(
            text(catalog.status_headline(s.lobby.packs.len()))
                .key("dialog.pack_picker.catalog_summary")
                .font(CAPTION_MED)
                .color(color)
                .w_full()
                .wrap(),
        )
        .child(
            text(format!(
                "Root: {} · source: {}",
                catalog.root.display(),
                catalog.root_source
            ))
            .key("dialog.pack_picker.catalog_root")
            .font(CAPTION)
            .color(ui.p.text_secondary)
            .w_full()
            .truncate(),
        );
    if !matches!(
        catalog.status,
        CatalogStatus::Ready | CatalogStatus::Fixture
    ) {
        summary_col = summary_col.child(
            text(catalog.status_detail())
                .key("dialog.pack_picker.catalog_detail")
                .font(CAPTION)
                .color(ui.p.text_muted)
                .w_full()
                .wrap(),
        );
    }
    if let Some(stale) = &catalog.stale_note {
        summary_col = summary_col.child(
            text(stale.clone())
                .key("dialog.pack_picker.catalog_stale")
                .font(CAPTION)
                .color(ui.p.warning)
                .w_full()
                .wrap(),
        );
    }
    if let Some(error) = &catalog.prefs_error {
        summary_col = summary_col.child(
            text(format!("Preferences: {error}"))
                .key("dialog.pack_picker.prefs_error")
                .font(CAPTION)
                .color(ui.p.warning)
                .w_full()
                .wrap(),
        );
    }
    let mut actions = row().gap(8.0).shrink();
    if let Some(label) = catalog.install_action_label() {
        actions = actions.child(
            secondary_button("dialog.pack_picker.install_prism", label, ui)
                .h(38.0)
                .on_press(|s: &mut State, tx: &mut Tx| s.start_prism_install_action(tx)),
        );
    }
    actions = actions.child(
        secondary_button("dialog.pack_picker.refresh", "Refresh", ui)
            .h(38.0)
            .on_press(|s: &mut State, tx: &mut Tx| s.refresh_catalog_action(tx)),
    );
    row()
        .key("dialog.pack_picker.catalog")
        .w_full()
        .shrink()
        .items_start()
        .gap(10.0)
        .padding(10.0)
        .radius(10.0)
        .fill(ui.p.surface_raised)
        .border(1.0, ui.p.separator)
        .child(summary_col)
        .child(actions)
}

pub(super) fn pack_picker(s: &State, ui: &Ui) -> El {
    let mut list = col().key("pack-list").w_full().gap(8.0);
    for pack in &s.lobby.packs {
        let selected = s.lobby.selected_pack.as_deref() == Some(pack.id.as_str());
        let duplicate = s.lobby.packs.iter().filter(|p| p.name == pack.name).count() > 1;
        let live_ui = s.catalog.live_ui();
        let controlify_unknown = live_ui && pack.controlify.is_none();
        let key = format!("dialog.pack_picker.pick:{}", pack.id);
        let pack_id = pack.id.clone();
        let label = if duplicate {
            format!(
                "Select {}, {}, {} (stable ID {})",
                pack.name, pack.minecraft, pack.loader, pack.id
            )
        } else if controlify_unknown {
            format!(
                "Select {}, {}, {} (Controlify status unknown)",
                pack.name, pack.minecraft, pack.loader
            )
        } else {
            format!("Select {}, {}, {}", pack.name, pack.minecraft, pack.loader)
        };
        let third_line = if duplicate {
            format!("Stable ID: {}", pack.id)
        } else {
            "Base instance".to_string()
        };
        let mut meta = col()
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
            .child(
                text(third_line)
                    .font(if duplicate { MONO } else { CAPTION })
                    .color(ui.p.text_muted)
                    .truncate(),
            );
        if controlify_unknown {
            meta = meta.child(
                text("Controlify: unknown")
                    .font(CAPTION)
                    .color(ui.p.warning)
                    .truncate(),
            );
        }
        let image = s.catalog.images.get(&pack.id);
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
                image,
                ui,
                if ui.compact() { 44.0 } else { 48.0 },
            ))
            .child(meta)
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
        let message = if s.catalog.live_ui() {
            match &s.catalog.status {
                CatalogStatus::Loading => "Scanning the read-only Prism catalog…".to_string(),
                CatalogStatus::MissingRoot => format!(
                    "Prism root not found at {}. Set it with --root or DECKSPLIT_ROOT, then Refresh.",
                    s.catalog.root.display()
                ),
                CatalogStatus::MissingPrism => format!(
                    "PrismLauncher folder not found under {}. Install portable Prism, then Refresh.",
                    s.catalog.root.display()
                ),
                CatalogStatus::MissingInstances => format!(
                    "Prism instances folder not found at {}. Open Prism once, then Refresh.",
                    s.catalog.instances_dir.display()
                ),
                CatalogStatus::Installing => format!(
                    "Installing Prism Launcher from GitHub… {}",
                    s.catalog.status_detail()
                ),
                CatalogStatus::InstallFailed(reason) => format!(
                    "Prism Launcher install failed: {reason}. Retry install or place portable Prism under {}.",
                    s.catalog.prism_dir.display()
                ),
                CatalogStatus::Error(reason) => format!("Catalog scan failed: {reason}"),
                CatalogStatus::Ready => "No base Prism instances found. Create or import a base instance in Prism Launcher, then Refresh. Generated player instances are not listed.".to_string(),
                CatalogStatus::Fixture => "The fixture catalog is empty.".to_string(),
            }
        } else {
            "The fixture catalog is empty. Close this dialog and load the sample catalog from the pack strip."
                .to_string()
        };
        list = list.child(
            text(message)
                .key("dialog.pack_picker.empty")
                .font(BODY)
                .color(ui.p.text_secondary)
                .w_full()
                .wrap(),
        );
    }

    let description = if s.catalog.live_ui() {
        "Base Prism instances only; generated player instances are not listed. Duplicate names stay distinguishable by stable ID. Controlify status stays unknown until mod metadata is scanned."
    } else {
        "Base instances only; generated player instances are not listed. A duplicate name stays distinguishable by stable ID."
    };
    let mut dialog = dialog_shell(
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
        text(description)
            .font(CAPTION)
            .color(ui.p.text_secondary)
            .w_full()
            .wrap(),
    );
    if s.catalog.live_ui() {
        dialog = dialog.child(catalog_panel(s, ui));
    }
    let dialog = dialog
        .child(
            col()
                .w_full()
                .max_h(if ui.compact() { 280.0 } else { 380.0 })
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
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
