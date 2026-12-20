//! Settings controller source, discovery status and remembered-binding summary.

use crate::labels::controller_owner_name;
use crate::model::State;
use crate::ui::{CAPTION, CAPTION_MED, LABEL, MONO, Ui};
use rune::{El, col, row, text};

pub(super) fn controllers_card(s: &State, ui: &Ui) -> El {
    let live = s.controllers.live();
    let connected = if live {
        s.controllers.connected
    } else {
        s.lobby
            .controllers
            .iter()
            .filter(|controller| controller.connected)
            .count()
    };
    let remembered = s
        .lobby
        .bindings
        .iter()
        .filter(|binding| binding.persistent)
        .count();
    let issues = s
        .controllers
        .issues
        .len()
        .max(if s.controllers.last_error.is_some() {
            1
        } else {
            0
        });
    let mut card = col()
        .key("settings-controllers")
        .w_full()
        .padding(14.0)
        .gap(6.0)
        .radius(12.0)
        .fill(ui.p.surface_raised)
        .border(1.0, ui.p.separator)
        .child(
            text("Controllers & remembered assignments")
                .font(LABEL)
                .color(ui.p.text_secondary),
        )
        .child(
            text(s.controllers.source.label())
                .key("settings-controllers-source")
                .font(MONO)
                .color(ui.p.text_secondary)
                .w_full()
                .wrap(),
        )
        .child(
            text(format!(
                "{connected} connected · {remembered} remembered · {} ignored virtual · {issues} issue(s)",
                s.controllers.ignored_virtual
            ))
            .key("settings-controllers-summary")
            .font(CAPTION_MED)
            .color(if issues > 0 {
                ui.p.warning
            } else {
                ui.p.success
            })
            .w_full()
            .wrap(),
        );

    let controllers: Vec<_> = s
        .lobby
        .controllers
        .iter()
        .filter(|controller| controller.connected)
        .take(6)
        .collect();
    if controllers.is_empty() {
        card = card.child(
            text("No controller is currently connected.")
                .key("settings-controllers-empty")
                .font(CAPTION)
                .color(ui.p.text_muted)
                .wrap(),
        );
    }
    for controller in controllers {
        let owner = controller_owner_name(s, &controller.live_id)
            .map(|name| format!(" · assigned to {name}"))
            .unwrap_or_default();
        card = card.child(
            row()
                .key(format!("settings-controllers-item:{}", controller.live_id))
                .w_full()
                .gap(6.0)
                .child(
                    text(format!(
                        "{} — {}{}",
                        controller.name, controller.identity_kind, owner
                    ))
                    .font(CAPTION)
                    .color(ui.p.text_primary)
                    .grow(1.0)
                    .shrink()
                    .wrap(),
                ),
        );
    }
    if let Some(error) = &s.controllers.last_error {
        card = card.child(
            text(format!("Controller snapshot error: {error}"))
                .key("settings-controllers-error")
                .font(CAPTION)
                .color(ui.p.warning)
                .w_full()
                .wrap(),
        );
    }
    if let Some(issue) = s.controllers.issues.first() {
        card = card.child(
            text(format!("Issue: {}", issue.message))
                .key("settings-controllers-issues")
                .font(CAPTION)
                .color(ui.p.warning)
                .w_full()
                .wrap(),
        );
    }
    card
}
