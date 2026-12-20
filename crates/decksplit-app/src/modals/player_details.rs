//! Player details: one workflow with main, controller assignment and swap subviews.

use decksplit_core::PlayerControllerStatus;

use crate::labels::{controller_name, status_label};
use crate::modals::details_assign::assign_view;
use crate::modals::details_swap::swap_view;
use crate::modals::{dialog_shell, modal_backdrop};
use crate::model::{DetailsView, Overlay, State};
use crate::theme::icons;
use crate::ui::{BODY_MED, CAPTION, CAPTION_MED, Ui, avatar, focusable, icon, secondary_button};
use rune::{El, ScrollSpec, Tx, col, el, row, text};

fn action_row(
    key: &str,
    label: &str,
    title: &str,
    caption: &str,
    icon_def: &'static rune::Icon,
    ui: &Ui,
) -> El {
    focusable(key, label, ui)
        .w_full()
        .shrink()
        .padding(12.0)
        .gap(12.0)
        .center_y()
        .radius(12.0)
        .fill(ui.p.surface_raised)
        .border(1.0, ui.p.separator)
        .hover_fill(ui.p.surface_hover)
        .press_fill(ui.p.surface_pressed)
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
                        .w_full()
                        .wrap(),
                ),
        )
}

fn binding_detail(status: &PlayerControllerStatus) -> String {
    match status {
        PlayerControllerStatus::Unassigned => "No controller assigned yet.".into(),
        PlayerControllerStatus::Remembered { controller } => format!(
            "Connected through a remembered binding ({}). Reconnects keep this player.",
            controller.identity_kind.to_lowercase()
        ),
        PlayerControllerStatus::SessionOnly { .. } => {
            "No reliable serial — assigned deliberately for this session only and will ask again after reconnect.".into()
        }
        PlayerControllerStatus::Disconnected { identity_kind, .. } => format!(
            "Controller is offline; excluded from the active split screen. Remembered evidence: {}.",
            identity_kind.to_lowercase()
        ),
        PlayerControllerStatus::Conflict { detail } => detail.clone(),
    }
}

fn main_view(s: &State, ui: &Ui) -> El {
    let Some(Overlay::PlayerDetails { player_id, .. }) = s.overlay.as_ref() else {
        return col();
    };
    let Some(row_data) = s
        .lobby
        .player_rows()
        .into_iter()
        .find(|row| row.player.id == *player_id)
    else {
        let dialog = dialog_shell(
            "player-details-dialog",
            "player-details-title",
            "Player unavailable",
            560.0,
            s.modal_opener(),
            "dialog.player_details.back",
            "Close",
            ui,
        )
        .child(
            text("That player is no longer in the lobby. Close this dialog to return safely to the lobby.")
                .font(CAPTION)
                .color(ui.p.text_secondary)
                .wrap(),
        )
        .child(
            row().w_full().justify_end().child(
                secondary_button("dialog.player_details.done", "Close", ui)
                    .on_press(|s: &mut State, tx: &mut Tx| s.close_overlay(tx)),
            ),
        );
        return modal_backdrop("player-details-backdrop", ui, dialog);
    };

    let id = row_data.player.id.clone();
    let color = s.player_color(&id);
    let active_pos = s.lobby.active_position(&id);
    let active_count = s.lobby.active_slot_count();
    let (status_word, _) = status_label(&row_data.status);
    let friendly = controller_name(&row_data.status);
    let position_text = match active_pos {
        Some(pos) => format!("Player {pos} · active output slot of {active_count}"),
        None => "Not in the active split screen".to_string(),
    };
    let initial = row_data
        .player
        .display_name
        .chars()
        .find(|c| !c.is_whitespace())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".into());
    let bound = !matches!(row_data.status, PlayerControllerStatus::Unassigned);
    let assign_title = if bound {
        "Change controller"
    } else {
        "Assign controller"
    };
    let assign_caption = if bound {
        "Choose another connected fixture controller. Confirm to replace or deliberately move it."
    } else {
        "Choose a connected fixture controller in simulation mode."
    };

    let mut body = col().w_full().gap(10.0);
    body = body.child(
        col()
            .w_full()
            .padding(14.0)
            .gap(10.0)
            .radius(12.0)
            .fill(ui.p.surface_raised)
            .border(1.0, ui.p.separator)
            .child(
                text(position_text.clone())
                    .key("dialog.player_details.position")
                    .font(CAPTION_MED)
                    .color(ui.p.text_secondary),
            )
            .child(
                row()
                    .w_full()
                    .center_y()
                    .gap(14.0)
                    .child(avatar(&initial, color, 56.0, false, ui))
                    .child(
                        col()
                            .grow(1.0)
                            .shrink()
                            .min_w(0.0)
                            .gap(2.0)
                            .child(text(status_word).font(BODY_MED).color(if bound {
                                ui.p.text_primary
                            } else {
                                ui.p.text_secondary
                            }))
                            .child(
                                text(friendly)
                                    .font(CAPTION)
                                    .color(ui.p.text_secondary)
                                    .truncate(),
                            )
                            .child(
                                text(format!("Minecraft alias: {}", row_data.player.alias))
                                    .font(CAPTION)
                                    .color(ui.p.text_muted)
                                    .truncate(),
                            ),
                    ),
            )
            .child(
                text(binding_detail(&row_data.status))
                    .font(CAPTION)
                    .color(ui.p.text_secondary)
                    .w_full()
                    .wrap(),
            ),
    );

    let assign = action_row(
        "dialog.player_details.assign",
        &format!("{assign_title} for {}", row_data.player.display_name),
        assign_title,
        assign_caption,
        &icons::CONTROLLER,
        ui,
    )
    .autofocus()
    .on_press(|s: &mut State, tx: &mut Tx| s.start_assign_in_details(tx));
    body = body.child(assign);

    if active_pos.is_some() && active_count >= 2 {
        body = body.child(
            action_row(
                "dialog.player_details.swap",
                &format!("Swap screen position for {}", row_data.player.display_name),
                "Swap screen position",
                "Choose another active player to exchange output positions. Controllers, aliases and colors stay with each player.",
                &icons::SWAP,
                ui,
            )
            .on_press(|s: &mut State, tx: &mut Tx| s.start_swap_in_details(tx)),
        );
    } else {
        let why = if active_pos.is_none() {
            "Assign a connected controller before swapping screen positions."
        } else {
            "Add another active player with a controller to swap screen positions."
        };
        body = body.child(
            text(why)
                .key("dialog.player_details.swap_unavailable")
                .font(CAPTION)
                .color(ui.p.text_muted)
                .w_full()
                .wrap(),
        );
    }

    if bound {
        let id_unassign = id.clone();
        body = body.child(
            action_row(
                "dialog.player_details.unassign",
                &format!("Unassign controller from {}", row_data.player.display_name),
                "Unassign controller",
                "Removes this controller assignment from the lobby and, in live mode, saved native preferences. Does not delete the player, alias, profile or worlds.",
                &icons::CLOSE,
                ui,
            )
            .on_press(move |s: &mut State, tx: &mut Tx| {
                s.unassign_player(&id_unassign);
                let opener = s.modal_opener();
                s.overlay = None;
                s.modal_error = None;
                tx.focus(opener, true);
                tx.instant();
            }),
        );
    }

    if let Some(error) = &s.modal_error {
        body = body.child(
            text(error.clone())
                .key("dialog.player_details.error")
                .role("alert")
                .font(CAPTION)
                .color(ui.p.error)
                .w_full()
                .wrap(),
        );
    }

    let scroll_body = col()
        .key("dialog.player_details.body")
        .w_full()
        .max_h((ui.height - 230.0).max(220.0))
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(body);

    let dialog = dialog_shell(
        "player-details-dialog",
        "player-details-title",
        row_data.player.display_name.clone(),
        560.0,
        s.modal_opener(),
        "dialog.player_details.back",
        "Close",
        ui,
    )
    .child(scroll_body)
    .child(
        row().w_full().justify_end().shrink().child(
            secondary_button("dialog.player_details.done", "Close", ui)
                .on_press(|s: &mut State, tx: &mut Tx| s.close_overlay(tx)),
        ),
    );
    modal_backdrop("player-details-backdrop", ui, dialog)
}

pub(super) fn player_details_modal(s: &State, ui: &Ui) -> El {
    match s.overlay.as_ref() {
        Some(Overlay::PlayerDetails {
            view: DetailsView::Assign,
            ..
        }) => assign_view(s, ui),
        Some(Overlay::PlayerDetails {
            view: DetailsView::Swap,
            ..
        }) => swap_view(s, ui),
        Some(Overlay::PlayerDetails {
            view: DetailsView::SwapConfirm { target_id },
            ..
        }) => crate::modals::details_swap::swap_confirm_view(s, ui, target_id),
        _ => main_view(s, ui),
    }
}
