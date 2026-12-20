//! Player rows, controller assignment entry points and connected-but-unassigned list.

use decksplit_core::{PlayerControllerStatus, PlayerRow};

use crate::model::State;
use crate::ui::{
    BODY_MED, BUTTON, LABEL, SMALL, TINY, Ui, badge, card, ghost_button, secondary_button,
    section_title,
};
use rune::{El, col, el, row, text};

fn player_row(row_data: &PlayerRow, ui: &Ui) -> El {
    let player_id = &row_data.player.id;
    let initial = row_data
        .player
        .display_name
        .chars()
        .next()
        .map(|c| c.to_ascii_uppercase().to_string())
        .unwrap_or_else(|| "?".into());

    let (controller_name, status_label, status_fg, status_bg, detail) = match &row_data.status {
        PlayerControllerStatus::Unassigned => (
            "No controller".to_string(),
            "Unassigned",
            ui.p.muted,
            ui.p.elevated,
            "Assign to pair with a press".to_string(),
        ),
        PlayerControllerStatus::Remembered { controller } => (
            controller.name.clone(),
            "Remembered",
            ui.p.focus,
            ui.p.success_bg,
            controller.identity_kind.clone(),
        ),
        PlayerControllerStatus::SessionOnly { controller } => (
            controller.name.clone(),
            "Session only",
            ui.p.warn,
            ui.p.warn_bg,
            "No serial · session only".to_string(),
        ),
        PlayerControllerStatus::Disconnected {
            name,
            identity_kind,
        } => (
            name.clone(),
            "Disconnected",
            ui.p.danger,
            ui.p.danger_bg,
            identity_kind.clone(),
        ),
        PlayerControllerStatus::Conflict { detail } => (
            "Controller conflict".to_string(),
            "Conflict",
            ui.p.danger,
            ui.p.danger_bg,
            detail.clone(),
        ),
    };

    let bound = !matches!(row_data.status, PlayerControllerStatus::Unassigned);
    let assign_label = if bound { "Change" } else { "Assign" };
    let assign_key = format!("assign:{player_id}");
    let unassign_key = format!("unassign:{player_id}");

    let mut actions = row().gap(6.0).center_y().child(
        secondary_button(assign_key, assign_label, ui)
            .h(38.0)
            .px(10.0)
            .on_press({
                let player_id = player_id.clone();
                move |s: &mut State| {
                    s.open_assignment(&player_id);
                }
            }),
    );
    if bound {
        actions = actions.child(
            ghost_button(unassign_key, "Remove", ui)
                .h(38.0)
                .px(8.0)
                .on_press({
                    let player_id = player_id.clone();
                    move |s: &mut State| s.unassign_player(&player_id)
                }),
        );
    }

    row()
        .key(format!("player:{player_id}"))
        .w_full()
        .center_y()
        .gap(10.0)
        .padding(if ui.compact { 10.0 } else { 12.0 })
        .radius(12.0)
        .fill(ui.p.elevated)
        .border(1.0, ui.p.border)
        .child(
            el().size(36.0, 36.0)
                .center()
                .radius(18.0)
                .fill(ui.p.accent.alpha(0.18))
                .border(1.0, ui.p.accent.alpha(0.45))
                .child(text(initial).font(BODY_MED).color(ui.p.focus)),
        )
        .child(
            col()
                .w(if ui.compact { 130.0 } else { 112.0 })
                .shrink()
                .gap(1.0)
                .child(
                    text(row_data.player.display_name.clone())
                        .font(BODY_MED)
                        .color(ui.p.text)
                        .truncate(),
                )
                .child(
                    text(format!("Alias {}", row_data.player.alias))
                        .font(SMALL)
                        .color(ui.p.muted)
                        .truncate(),
                ),
        )
        .child(
            col()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .gap(3.0)
                .child(
                    text(controller_name)
                        .font(LABEL)
                        .color(if bound { ui.p.text } else { ui.p.muted })
                        .truncate(),
                )
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(badge(status_label, status_fg, status_bg))
                        .child(
                            text(detail)
                                .font(TINY)
                                .color(ui.p.muted)
                                .grow(1.0)
                                .shrink()
                                .truncate(),
                        ),
                ),
        )
        .child(actions)
}

pub(super) fn players_card(s: &State, ui: &Ui) -> El {
    let active = s.lobby.active_slot_count();
    let connected = s.lobby.connected_controllers().len();
    let player_rows = s.lobby.player_rows();

    let mut body = col().w_full().gap(8.0);
    for row_data in &player_rows {
        body = body.child(player_row(row_data, ui));
    }

    let unassigned = s.lobby.unassigned_controllers();
    if !unassigned.is_empty() {
        body = body.child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .pt(4.0)
                .child(text("Connected, unassigned").font(TINY).color(ui.p.faint))
                .child(badge(
                    format!("{} available", unassigned.len()),
                    ui.p.muted,
                    ui.p.elevated,
                )),
        );
        for controller in unassigned {
            body = body.child(
                row()
                    .key(format!("unassigned:{}", controller.live_id))
                    .w_full()
                    .center_y()
                    .gap(8.0)
                    .px(10.0)
                    .py(6.0)
                    .radius(8.0)
                    .fill(ui.p.bg)
                    .child(
                        text(controller.name.clone())
                            .font(SMALL)
                            .color(ui.p.muted)
                            .grow(1.0)
                            .shrink()
                            .truncate(),
                    )
                    .child(
                        text(format!("{} · not assigned", controller.identity_kind))
                            .font(TINY)
                            .color(ui.p.faint)
                            .shrink()
                            .truncate(),
                    ),
            );
        }
    }

    let can_add = player_rows.len() < 4;
    let add_row = if can_add {
        row().w_full().gap(8.0).items_center().child(
            secondary_button("add-player", "+ Add fixture player", ui)
                .h(38.0)
                .px(12.0)
                .on_press(|s: &mut State| s.add_fixture_player()),
        )
    } else {
        row()
            .w_full()
            .gap(8.0)
            .items_center()
            .child(
                el().key("add-player")
                    .role("button")
                    .disabled(true)
                    .aria_disabled(true)
                    .focusable(false)
                    .h(38.0)
                    .px(12.0)
                    .center()
                    .radius(10.0)
                    .fill(ui.p.elevated)
                    .border(1.0, ui.p.border)
                    .opacity(0.5)
                    .child(text("+ Add fixture player").font(BUTTON).color(ui.p.faint)),
            )
            .child(
                text("Maximum 4 local players reached.")
                    .font(TINY)
                    .color(ui.p.warn)
                    .grow(1.0)
                    .shrink()
                    .wrap(),
            )
    };

    card("players-card", ui)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(8.0)
                .child(section_title("Players", ui))
                .child(badge(
                    format!("{active} active · {connected} connected"),
                    ui.p.muted,
                    ui.p.elevated,
                )),
        )
        .child(body)
        .child(add_row)
}
