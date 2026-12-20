//! Compact preflight blockers and warnings card.

use crate::model::State;
use crate::ui::{SMALL, Ui, badge, card, section_title};
use rune::{El, col, row, text};

pub(super) fn validation_card(s: &State, ui: &Ui) -> El {
    let validation = s.lobby.validate();
    let ready = validation.is_ready();
    let mut body = col().w_full().gap(6.0);

    if validation.blockers.is_empty() && validation.warnings.is_empty() {
        body = body.child(
            text("No blockers or warnings. Fixture Play will validate again before simulating.")
                .font(SMALL)
                .color(ui.p.muted)
                .w_full()
                .wrap(),
        );
    }
    for (i, blocker) in validation.blockers.iter().enumerate() {
        body = body.child(
            row()
                .key(format!("blocker-{i}"))
                .w_full()
                .items_start()
                .gap(8.0)
                .child(badge("Blocking", ui.p.danger, ui.p.danger_bg))
                .child(
                    text(blocker.clone())
                        .font(SMALL)
                        .color(ui.p.text)
                        .grow(1.0)
                        .shrink()
                        .wrap(),
                ),
        );
    }
    for (i, warning) in validation.warnings.iter().enumerate() {
        body = body.child(
            row()
                .key(format!("warning-{i}"))
                .w_full()
                .items_start()
                .gap(8.0)
                .child(badge("Warning", ui.p.warn, ui.p.warn_bg))
                .child(
                    text(warning.clone())
                        .font(SMALL)
                        .color(ui.p.muted)
                        .grow(1.0)
                        .shrink()
                        .wrap(),
                ),
        );
    }

    card("validation-card", ui)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(section_title("Preflight", ui))
                .child(if ready {
                    badge("No blockers", ui.p.focus, ui.p.success_bg)
                } else {
                    badge(
                        format!("{} blocker(s)", validation.blockers.len()),
                        ui.p.danger,
                        ui.p.danger_bg,
                    )
                }),
        )
        .child(body)
}
