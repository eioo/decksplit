//! DeckSplit M1.5 fixture lobby: native Rune hybrid player lobby + split-screen canvas.

#![forbid(unsafe_code)]

mod actions;
mod labels;
mod lobby_view;
mod modals;
mod model;
mod scenes;
mod theme;
mod ui;
mod view;

use model::State;
use rune::AppSpec;
use scenes::{
    scene_about, scene_ambiguous, scene_assignment, scene_assignment_conflict, scene_connection,
    scene_default, scene_disconnected, scene_four_players, scene_issues, scene_join,
    scene_launch_failure, scene_left_right, scene_logs, scene_long_names, scene_menu,
    scene_no_packs, scene_no_players, scene_one_player, scene_open_prism, scene_pack_picker,
    scene_player_details, scene_player_swap, scene_running, scene_settings, scene_swap_confirm,
    scene_swapped, scene_three_players, scene_warning,
};

fn main() {
    rune::run(AppSpec::<State> {
        scenes: &[
            ("default", scene_default),
            ("four-players", scene_four_players),
            ("three-players", scene_three_players),
            ("one-player", scene_one_player),
            ("no-players", scene_no_players),
            ("no-packs", scene_no_packs),
            ("ambiguous", scene_ambiguous),
            ("disconnected", scene_disconnected),
            ("warning", scene_warning),
            ("long-names", scene_long_names),
            ("left-right", scene_left_right),
            ("swapped", scene_swapped),
            ("player-details", scene_player_details),
            ("player-swap", scene_player_swap),
            ("swap-confirm", scene_swap_confirm),
            ("assignment", scene_assignment),
            ("assignment-conflict", scene_assignment_conflict),
            ("join", scene_join),
            ("connection", scene_connection),
            ("issues", scene_issues),
            ("open-prism", scene_open_prism),
            ("menu", scene_menu),
            ("running", scene_running),
            ("launch-failure", scene_launch_failure),
            ("pack-picker", scene_pack_picker),
            ("settings", scene_settings),
            ("logs", scene_logs),
            ("about", scene_about),
        ],
        min_size: Some((720.0, 540.0)),
        poll: Some(model::initial_focus_poll),
        ..AppSpec::new(
            "DeckSplit — Fixture Lobby",
            (1280.0, 800.0),
            State::default,
            view::view,
        )
    });
}
