//! One wide modpack strip: icon, title/metadata, catalog status and separate actions.

use crate::catalog::CatalogTone;
use crate::model::{Overlay, State};
use crate::theme::icons;
use crate::ui::{
    BODY, BODY_MED, BUTTON_SMALL, CAPTION, CAPTION_MED, MONO, PACK_TITLE, Ui, focusable, icon,
    pack_icon, secondary_button,
};
use rune::{Color, El, Tx, col, el, row, text};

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

fn tone_color(tone: CatalogTone, ui: &Ui) -> (Color, &'static rune::Icon) {
    match tone {
        CatalogTone::Neutral => (ui.p.text_secondary, &icons::INFO),
        CatalogTone::Success => (ui.p.success, &icons::CHECK),
        CatalogTone::Warning => (ui.p.warning, &icons::WARNING),
        CatalogTone::Error => (ui.p.error, &icons::ERROR),
    }
}

pub fn pack_section(s: &State, ui: &Ui) -> El {
    let strip = pack_strip(s, ui);
    if !s.catalog.live_ui() {
        return strip;
    }
    col()
        .key("pack-section")
        .w_full()
        .shrink()
        .gap(if ui.compact() { 6.0 } else { 8.0 })
        .child(strip)
        .child(catalog_status_row(s, ui))
}

fn catalog_status_row(s: &State, ui: &Ui) -> El {
    let catalog = &s.catalog;
    let tone = catalog.tone();
    let (color, icon_def) = tone_color(tone, ui);
    let pack_count = s.lobby.packs.len();
    let summary = catalog.status_headline(pack_count);
    let mut details = col()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(2.0)
        .child(
            text(summary.clone())
                .key("catalog-summary")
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
            .key("catalog-root")
            .font(CAPTION)
            .color(ui.p.text_secondary)
            .w_full()
            .truncate(),
        )
        .child(
            text(format!("Preferences: {}", catalog.prefs_status_label()))
                .key("catalog-prefs")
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
        details = details.child(
            text(stale.clone())
                .key("catalog-stale")
                .font(CAPTION)
                .color(ui.p.warning)
                .w_full()
                .wrap(),
        );
    }
    if !catalog.issues.is_empty() {
        let mut issue_text = format!("Issue: {}", catalog.issues[0].diagnostic());
        if catalog.issues.len() > 1 {
            issue_text.push_str(&format!(" (+{} more)", catalog.issues.len() - 1));
        }
        details = details.child(
            text(issue_text)
                .key("catalog-issues")
                .font(CAPTION)
                .color(ui.p.warning)
                .w_full()
                .wrap(),
        );
    }
    if let Some(progress) = catalog.install_progress_label() {
        details = details.child(
            text(progress)
                .key("catalog-install-progress")
                .font(CAPTION)
                .color(ui.p.text_secondary)
                .w_full()
                .wrap(),
        );
    }
    let label = format!(
        "Prism catalog status: {summary}; root {}; preferences {}",
        catalog.root.display(),
        catalog.prefs_status_label()
    );
    row()
        .key("catalog-status")
        .role("status")
        .label(label)
        .w_full()
        .shrink()
        .items_start()
        .gap(10.0)
        .px(if ui.compact() { 10.0 } else { 14.0 })
        .py(if ui.compact() { 8.0 } else { 10.0 })
        .radius(12.0)
        .fill(ui.p.surface)
        .border(1.0, color.alpha(0.35))
        .child(
            el().size(22.0, 22.0)
                .center()
                .child(icon(icon_def, 18.0, color)),
        )
        .child(details)
        .child({
            let mut actions = row().gap(8.0).shrink();
            if let Some(label) = catalog.install_action_label() {
                actions = actions.child(
                    action_button("pack.install_prism", label, Some(&icons::REFRESH), ui)
                        .h(if ui.comfortable() { 40.0 } else { 36.0 })
                        .on_press(|s: &mut State, tx: &mut Tx| s.start_prism_install_action(tx)),
                );
            }
            actions.child(
                action_button("pack.refresh", "Refresh", Some(&icons::REFRESH), ui)
                    .h(if ui.comfortable() { 40.0 } else { 36.0 })
                    .on_press(|s: &mut State, tx: &mut Tx| s.refresh_catalog_action(tx)),
            )
        })
}

pub fn pack_strip(s: &State, ui: &Ui) -> El {
    let icon_size = if ui.comfortable() { 56.0 } else { 46.0 };
    let (title, subtitle) = match s.lobby.selected_pack() {
        Some(pack) => (pack.name.clone(), pack.subtitle()),
        None if s.catalog.live_ui() => (s.catalog.status_title(), s.catalog.status_detail()),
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
    let selected_id = s.lobby.selected_pack().map(|p| p.id.as_str());
    let selected_image = selected_id.and_then(|id| s.catalog.images.get(id));
    let tone = if s.lobby.selected_pack().is_none() && s.catalog.live_ui() {
        Some(s.catalog.tone())
    } else {
        None
    };

    let mut actions = row().gap(8.0).center_y().shrink();
    if s.catalog.live_ui() {
        actions = actions.child(
            action_button("pack.open_prism", "Open Prism", Some(&icons::INFO), ui)
                .on_press(|s: &mut State, tx: &mut Tx| s.open_prism_action(tx)),
        );
        if s.lobby.selected_pack().is_some() {
            actions = actions.child(
                action_button("pack.change", "Change", Some(&icons::CHEVRON_DOWN), ui)
                    .on_press(|s: &mut State| s.open_overlay(Overlay::PackPicker)),
            );
        } else {
            actions = actions.child(
                action_button("pack.change", "Choose modpack", None, ui)
                    .on_press(|s: &mut State| s.open_overlay(Overlay::PackPicker)),
            );
        }
    } else if s.lobby.selected_pack().is_some() {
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

    let border = match tone {
        Some(tone) => tone_color(tone, ui).0.alpha(0.45),
        None => ui.p.separator,
    };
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
        .border(1.0, border)
        .child(
            row()
                .gap(14.0)
                .center_y()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .child(pack_icon(icon_name, selected_image, ui, icon_size))
                .child(meta),
        )
        .child(actions)
}

fn info_line(label: &str, value: String, key: &str, ui: &Ui) -> El {
    row()
        .w_full()
        .items_start()
        .gap(10.0)
        .child(
            text(label.to_string())
                .font(CAPTION)
                .color(ui.p.text_muted)
                .w(104.0)
                .shrink(),
        )
        .child(
            text(value)
                .key(key)
                .font(MONO)
                .color(ui.p.text_primary)
                .grow(1.0)
                .shrink()
                .wrap(),
        )
}

/// Open Prism dialog. Fixture mode explains the simulation; live mode reports launch errors,
/// managed paths and the detected portable executable without starting Minecraft.
pub fn open_prism_modal(s: &State, ui: &Ui) -> El {
    use crate::modals::{dialog_shell, modal_backdrop};
    let live = s.catalog.live_ui();
    let pack = s
        .lobby
        .selected_pack()
        .map(|p| p.name.clone())
        .unwrap_or_else(|| "Minecraft".into());

    let body = if live {
        let mut body = col().w_full().gap(10.0);
        if let Some(reason) = &s.modal_error {
            body = body
                .child(
                    text("Prism Launcher was not opened")
                        .key("open-prism-title-state")
                        .font(BODY_MED)
                        .color(ui.p.error)
                        .w_full()
                        .wrap(),
                )
                .child(
                    text(reason.clone())
                        .key("open-prism-error")
                        .role("alert")
                        .font(BODY)
                        .color(ui.p.error)
                        .w_full()
                        .wrap(),
                );
        } else {
            body = body.child(
                text("Open Prism starts only the detected portable Prism Launcher executable. DeckSplit does not modify Prism metadata and does not launch Minecraft.")
                    .font(BODY_MED)
                    .color(ui.p.text_primary)
                    .w_full()
                    .wrap(),
            );
        }
        let exe = s
            .catalog
            .prism_exe
            .clone()
            .unwrap_or_else(|| "Not detected".into());
        body = body
            .child(info_line(
                "Root",
                s.catalog.root.display().to_string(),
                "open-prism-root",
                ui,
            ))
            .child(info_line(
                "Prism folder",
                s.catalog.prism_dir.display().to_string(),
                "open-prism-prism-dir",
                ui,
            ))
            .child(info_line(
                "Executable",
                if exe == "Not detected" {
                    exe
                } else {
                    s.catalog.prism_dir.join(&exe).display().to_string()
                },
                "open-prism-executable",
                ui,
            ))
            .child(
                text("No Minecraft, Java or Gamescope process is started by Open Prism.")
                    .font(CAPTION)
                    .color(ui.p.text_secondary)
                    .w_full()
                    .wrap(),
            );
        body
    } else {
        col()
            .w_full()
            .gap(10.0)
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
                text("Fixture mode never starts Prism, Minecraft or any other process. Live mode reads the managed Prism catalog read-only and opens only the detected portable Prism Launcher executable.")
                    .font(BODY)
                    .color(ui.p.text_secondary)
                    .w_full()
                    .wrap(),
            )
    };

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
    .child(body)
    .child(
        row().w_full().justify_end().child(
            secondary_button("dialog.open_prism.done", "Done", ui)
                .on_press(|s: &mut State, tx: &mut Tx| s.close_overlay(tx)),
        ),
    );
    modal_backdrop("open-prism-backdrop", ui, dialog)
}
