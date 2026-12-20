//! DeckSplit M1 fixture lobby: original native Rune UI backed by the pure `decksplit-core` state.

#![forbid(unsafe_code)]

mod lobby_view;
mod modals;
mod model;
mod scenes;
mod ui;
mod view;

use model::State;
use rune::AppSpec;
use scenes::{
    scene_about, scene_ambiguous, scene_assignment, scene_assignment_conflict, scene_default,
    scene_disconnected, scene_four_players, scene_launch_failure, scene_logs, scene_no_packs,
    scene_pack_picker, scene_running, scene_settings, scene_warning,
};

fn main() {
    rune::run(AppSpec::<State> {
        scenes: &[
            ("default", scene_default),
            ("four-players", scene_four_players),
            ("no-packs", scene_no_packs),
            ("ambiguous", scene_ambiguous),
            ("disconnected", scene_disconnected),
            ("warning", scene_warning),
            ("assignment", scene_assignment),
            ("assignment-conflict", scene_assignment_conflict),
            ("running", scene_running),
            ("launch-failure", scene_launch_failure),
            ("pack-picker", scene_pack_picker),
            ("settings", scene_settings),
            ("logs", scene_logs),
            ("about", scene_about),
        ],
        min_size: Some((720.0, 540.0)),
        ..AppSpec::new(
            "DeckSplit — Fixture Lobby",
            (1280.0, 800.0),
            State::default,
            view::view,
        )
    });
}
