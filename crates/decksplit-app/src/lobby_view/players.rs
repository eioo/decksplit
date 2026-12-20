//! Player cards (who), compact grid, empty state and join affordance.

use decksplit_core::PlayerControllerStatus;

use crate::labels::{controller_name, status_label};
use crate::model::{Overlay, State};
use crate::theme::icons;
use crate::ui::{
    BODY, BODY_MED, BUTTON, CAPTION, CAPTION_MED, PLAYER_NAME, PLAYER_NAME_COMPACT, Ui, avatar,
    focusable, focusable_with, icon, section_title, status_line,
};
use rune::{Align, El, col, el, row, text};

fn status_icon(
    status: &PlayerControllerStatus,
) -> (Option<&'static rune::Icon>, rune::Color, rune::Color) {
    let p = crate::theme::Palette::dark();
    match status {
        PlayerControllerStatus::Remembered { .. } => (Some(&icons::CHECK), p.success, p.success),
        PlayerControllerStatus::SessionOnly { .. } => (Some(&icons::WARNING), p.warning, p.warning),
        PlayerControllerStatus::Unassigned => {
            (Some(&icons::CONTROLLER), p.text_muted, p.text_muted)
        }
        PlayerControllerStatus::Disconnected { .. } => (Some(&icons::ERROR), p.error, p.error),
        PlayerControllerStatus::Conflict { .. } => (Some(&icons::WARNING), p.error, p.error),
    }
}

fn centered_card(s: &State, player_id: &str, ui: &Ui) -> El {
    let row_data = s
        .lobby
        .player_rows()
        .into_iter()
        .find(|row| row.player.id == player_id)
        .expect("card player exists");
    let color = s.player_color(player_id);
    let active_pos = s.lobby.active_position(player_id);
    let position_label = active_pos
        .map(|n| format!("Player {n}"))
        .unwrap_or_else(|| "Not in split".into());
    let (status_word, _) = status_label(&row_data.status);
    let friendly = controller_name(&row_data.status);
    let (status_icon_def, status_color, _) = status_icon(&row_data.status);
    let highlight = s.focused_preview_player.as_deref() == Some(player_id);

    let id_for_focus = player_id.to_owned();
    let id_for_press = player_id.to_owned();
    let opener = format!("player.card:{player_id}");
    let opener_for_press = opener.clone();
    let label = format!(
        "Player details for {} — {}, {}",
        row_data.player.display_name, friendly, status_word
    );

    let initial = row_data
        .player
        .display_name
        .chars()
        .find(|c| !c.is_whitespace())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".into());

    let mut card = focusable_with(col(), format!("player.card:{player_id}"), label, ui)
        .w_full()
        .h(ui.card_height(false))
        .shrink()
        .padding(if ui.comfortable() { 16.0 } else { 14.0 })
        .gap(if ui.comfortable() { 8.0 } else { 6.0 })
        .items_center()
        .radius(12.0)
        .fill(ui.p.surface)
        .border(
            if highlight { 1.5 } else { 1.0 },
            if highlight {
                color.accent
            } else {
                ui.p.separator
            },
        )
        .hover_fill(ui.p.surface_raised)
        .press_fill(ui.p.surface_pressed)
        .chain_on_focus_change(move |s: &mut State, focused, _| {
            if focused {
                s.focused_preview_player = Some(id_for_focus.clone());
            } else if s.focused_preview_player.as_deref() == Some(id_for_focus.as_str()) {
                s.focused_preview_player = None;
            }
        })
        .on_press(move |s: &mut State| {
            s.open_player_details(&id_for_press, opener_for_press.clone());
        });

    card = card
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    text(position_label)
                        .font(CAPTION_MED)
                        .color(ui.p.text_secondary),
                )
                .child(icon(
                    status_icon_def.unwrap_or(&icons::CONTROLLER),
                    18.0,
                    status_color,
                )),
        )
        .child(avatar(&initial, color, 52.0, false, ui))
        .child(
            text(row_data.player.display_name.clone())
                .font(PLAYER_NAME)
                .color(ui.p.text_primary)
                .align(Align::Center)
                .w_full()
                .truncate(),
        )
        .child(
            text(friendly)
                .font(BODY)
                .color(ui.p.text_secondary)
                .align(Align::Center)
                .w_full()
                .truncate(),
        )
        .child(status_line(status_icon_def, status_word, status_color, ui));

    if row_data.player.alias != row_data.player.display_name && !ui.short() {
        card = card.child(
            text(format!("Alias {}", row_data.player.alias))
                .font(CAPTION)
                .color(ui.p.text_muted)
                .truncate(),
        );
    }
    card
}

fn compact_card(s: &State, player_id: &str, ui: &Ui) -> El {
    let row_data = s
        .lobby
        .player_rows()
        .into_iter()
        .find(|row| row.player.id == player_id)
        .expect("card player exists");
    let color = s.player_color(player_id);
    let active_pos = s.lobby.active_position(player_id);
    let position_label = active_pos
        .map(|n| format!("Player {n}"))
        .unwrap_or_else(|| "Not in split".into());
    let (status_word, _) = status_label(&row_data.status);
    let friendly = controller_name(&row_data.status);
    let (status_icon_def, status_color, _) = status_icon(&row_data.status);
    let highlight = s.focused_preview_player.as_deref() == Some(player_id);

    let id_for_focus = player_id.to_owned();
    let id_for_press = player_id.to_owned();
    let opener_for_press = format!("player.card:{player_id}");
    let label = format!(
        "Player details for {} — {}, {}",
        row_data.player.display_name, friendly, status_word
    );

    let initial = row_data
        .player
        .display_name
        .chars()
        .find(|c| !c.is_whitespace())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".into());

    let avatar_size = if ui.comfortable() { 44.0 } else { 38.0 };
    focusable_with(row(), format!("player.card:{player_id}"), label, ui)
        .w_full()
        .h(ui.card_height(true))
        .shrink()
        .padding(if ui.comfortable() { 14.0 } else { 12.0 })
        .gap(if ui.comfortable() { 14.0 } else { 10.0 })
        .center_y()
        .radius(12.0)
        .fill(ui.p.surface)
        .border(
            if highlight { 1.5 } else { 1.0 },
            if highlight {
                color.accent
            } else {
                ui.p.separator
            },
        )
        .hover_fill(ui.p.surface_raised)
        .press_fill(ui.p.surface_pressed)
        .chain_on_focus_change(move |s: &mut State, focused, _| {
            if focused {
                s.focused_preview_player = Some(id_for_focus.clone());
            } else if s.focused_preview_player.as_deref() == Some(id_for_focus.as_str()) {
                s.focused_preview_player = None;
            }
        })
        .on_press(move |s: &mut State| {
            s.open_player_details(&id_for_press, opener_for_press.clone());
        })
        .child(avatar(&initial, color, avatar_size, true, ui))
        .child(
            col()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .gap(if ui.comfortable() { 4.0 } else { 2.0 })
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .justify_between()
                        .gap(6.0)
                        .child(
                            text(position_label)
                                .font(CAPTION_MED)
                                .color(ui.p.text_secondary)
                                .truncate(),
                        )
                        .child(icon(
                            status_icon_def.unwrap_or(&icons::CONTROLLER),
                            16.0,
                            status_color,
                        )),
                )
                .child(
                    text(row_data.player.display_name.clone())
                        .font(PLAYER_NAME_COMPACT)
                        .color(ui.p.text_primary)
                        .truncate(),
                )
                .child(
                    text(friendly)
                        .font(BODY)
                        .color(ui.p.text_secondary)
                        .truncate(),
                )
                .child(status_line(status_icon_def, status_word, status_color, ui)),
        )
}

fn empty_state(s: &State, ui: &Ui) -> El {
    let available = s.lobby.unassigned_controllers().len();
    let caption = if available > 0 {
        format!("{available} controller(s) available in fixture mode")
    } else {
        "No controllers available — add a waiting player".into()
    };
    let join = focusable("player.join", "Add a player", ui)
        .h(48.0)
        .px(18.0)
        .gap(8.0)
        .center_y()
        .radius(10.0)
        .fill(ui.p.surface_raised)
        .border(1.0, ui.p.border_subtle)
        .hover_fill(ui.p.surface_hover)
        .press_fill(ui.p.surface_pressed)
        .on_press(|s: &mut State| s.open_overlay(Overlay::Join))
        .child(icon(&icons::USER_PLUS, 20.0, ui.p.text_primary))
        .child(text("Add player").font(BUTTON).color(ui.p.text_primary));

    col()
        .key("players-empty")
        .w_full()
        .h(ui.card_height(false))
        .center()
        .gap(10.0)
        .padding(20.0)
        .radius(12.0)
        .fill(ui.p.surface)
        .border(1.0, ui.p.separator)
        .child(
            el().size(52.0, 52.0)
                .center()
                .radius(26.0)
                .fill(ui.p.surface_raised)
                .child(icon(&icons::USER_PLUS, 24.0, ui.p.text_secondary)),
        )
        .child(
            text("No players yet")
                .font(BODY_MED)
                .color(ui.p.text_primary),
        )
        .child(
            text("Add a player to start building the local split-screen lobby.")
                .font(CAPTION)
                .color(ui.p.text_secondary)
                .align(Align::Center)
                .max_w(360.0)
                .wrap(),
        )
        .child(join)
        .child(text(caption).font(CAPTION).color(ui.p.text_muted))
}

fn join_tile(s: &State, ui: &Ui) -> El {
    let available = s.lobby.unassigned_controllers().len();
    let caption = if available > 0 {
        format!("{available} controller(s) available")
    } else {
        "Players can wait".into()
    };
    focusable_with(row(), "player.join", "Add a player", ui)
        .w_full()
        .h(ui.card_height(true))
        .shrink()
        .padding(14.0)
        .gap(12.0)
        .center_y()
        .radius(12.0)
        .fill(ui.p.surface)
        .border(1.0, ui.p.border_subtle)
        .hover_fill(ui.p.surface_raised)
        .press_fill(ui.p.surface_pressed)
        .on_press(|s: &mut State| s.open_overlay(Overlay::Join))
        .child(
            el().size(42.0, 42.0)
                .center()
                .radius(21.0)
                .fill(ui.p.surface_raised)
                .child(icon(&icons::USER_PLUS, 20.0, ui.p.text_secondary)),
        )
        .child(
            col()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .gap(2.0)
                .child(text("Add player").font(BUTTON).color(ui.p.text_primary))
                .child(
                    text(caption)
                        .font(CAPTION)
                        .color(ui.p.text_secondary)
                        .truncate(),
                ),
        )
}

fn join_strip(s: &State, ui: &Ui) -> El {
    let roster = s.lobby.players.len();
    let active = s.lobby.active_slot_count();
    if roster == 0 || (roster >= 4 && active >= 4) || (roster >= 4 && active == roster) {
        return col();
    }
    let available = s.lobby.unassigned_controllers().len();
    let label = if roster < 4 {
        "Add player"
    } else {
        "Assign player"
    };
    let key = "player.join";
    let label_full = format!("{label} — {available} controller(s) available");
    let caption = if available > 0 {
        format!("{available} controller(s) available")
    } else {
        "No controllers available — players can wait".into()
    };
    focusable_with(row(), key, label_full, ui)
        .w_full()
        .h(if ui.comfortable() { 48.0 } else { 44.0 })
        .shrink()
        .px(14.0)
        .gap(10.0)
        .center_y()
        .radius(10.0)
        .fill(ui.p.surface_raised)
        .border(1.0, ui.p.border_subtle)
        .hover_fill(ui.p.surface_hover)
        .press_fill(ui.p.surface_pressed)
        .on_press(|s: &mut State| s.open_overlay(Overlay::Join))
        .child(icon(&icons::USER_PLUS, 18.0, ui.p.text_primary))
        .child(
            text(label.to_string())
                .font(BUTTON)
                .color(ui.p.text_primary),
        )
        .child(
            text(caption)
                .font(CAPTION)
                .color(ui.p.text_secondary)
                .grow(1.0)
                .shrink()
                .truncate(),
        )
}

fn card_by_width(s: &State, player_id: &str, compact_cards: bool, ui: &Ui) -> El {
    if compact_cards || ui.compact() {
        compact_card(s, player_id, ui)
    } else {
        centered_card(s, player_id, ui)
    }
}

pub fn players_section(s: &State, ui: &Ui) -> El {
    let players: Vec<String> = s.lobby.players.iter().map(|p| p.id.clone()).collect();
    let roster = players.len();
    let active = s.lobby.active_slot_count();
    let count_label = if roster == 0 {
        "0 players".to_string()
    } else if active == roster {
        format!("{roster} player{}", if roster == 1 { "" } else { "s" })
    } else {
        format!("{active} active · {roster} in lobby")
    };

    let mut body = col().w_full().gap(ui.section_gap);
    if roster == 0 {
        body = body.child(empty_state(s, ui));
    } else {
        let compact_cards = roster >= 3;
        let mut grid = col().w_full().gap(if ui.section_gap > 10.0 {
            12.0
        } else {
            ui.section_gap
        });
        if roster <= 2 {
            let mut row_cards = row().w_full().gap(ui.section_gap).items_start();
            for id in &players {
                row_cards = row_cards.child(
                    col()
                        .grow(1.0)
                        .shrink()
                        .min_w(0.0)
                        .child(card_by_width(s, id, false, ui)),
                );
            }
            grid = grid.child(row_cards);
        } else {
            // 2-column compact grid; with three players the fourth cell is the Add tile.
            let mut row_one = row().w_full().gap(ui.section_gap).items_start();
            for id in players.iter().take(2) {
                row_one = row_one.child(col().grow(1.0).shrink().min_w(0.0).child(card_by_width(
                    s,
                    id,
                    compact_cards,
                    ui,
                )));
            }
            grid = grid.child(row_one);
            if roster == 4 {
                let mut row_two = row().w_full().gap(ui.section_gap).items_start();
                for id in players.iter().skip(2) {
                    row_two =
                        row_two.child(col().grow(1.0).shrink().min_w(0.0).child(card_by_width(
                            s,
                            id,
                            compact_cards,
                            ui,
                        )));
                }
                grid = grid.child(row_two);
            } else {
                grid = grid.child(
                    row()
                        .w_full()
                        .gap(ui.section_gap)
                        .items_start()
                        .child(col().grow(1.0).shrink().min_w(0.0).child(card_by_width(
                            s,
                            &players[2],
                            compact_cards,
                            ui,
                        )))
                        .child(col().grow(1.0).shrink().min_w(0.0).child(join_tile(s, ui))),
                );
            }
        }
        body = body.child(grid);
        if roster <= 2 {
            body = body.child(join_strip(s, ui));
        }
    }

    let heading = row()
        .w_full()
        .center_y()
        .justify_between()
        .gap(12.0)
        .child(section_title("Local multiplayer", ui))
        .child(
            text(count_label)
                .key("players-count")
                .font(CAPTION_MED)
                .color(ui.p.text_secondary),
        );

    col()
        .key("players-section")
        .w_full()
        .gap(ui.section_gap)
        .child(heading)
        .child(body)
}
