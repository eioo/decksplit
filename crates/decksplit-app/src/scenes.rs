//! Deterministic fixture scenes used by the Rune scene selector and headless tools.

use decksplit_core::{Controller, ControllerBinding, Player, SessionState};

use crate::model::{Overlay, State};

fn four_player_fixture(state: &mut State) {
    state.lobby.players = vec![
        Player {
            id: "player-kalle".into(),
            display_name: "Kalle".into(),
            alias: "Kalle".into(),
        },
        Player {
            id: "player-alina".into(),
            display_name: "Alina".into(),
            alias: "Alina".into(),
        },
        Player {
            id: "player-mika".into(),
            display_name: "Mika".into(),
            alias: "Mika".into(),
        },
        Player {
            id: "player-sam".into(),
            display_name: "Sam".into(),
            alias: "Sam".into(),
        },
    ];
    state.lobby.controllers = vec![
        Controller {
            live_id: "evdev-deck".into(),
            name: "Steam Deck Controller".into(),
            identity_kind: "Unique serial".into(),
            identity_key: Some("serial:deck-builtin".into()),
            connected: true,
        },
        Controller {
            live_id: "evdev-xbox".into(),
            name: "Xbox Wireless Controller".into(),
            identity_kind: "Unique serial".into(),
            identity_key: Some("serial:xbox-a1".into()),
            connected: true,
        },
        Controller {
            live_id: "evdev-8bitdo".into(),
            name: "8BitDo Ultimate".into(),
            identity_kind: "Unique serial".into(),
            identity_key: Some("serial:8bitdo-b2".into()),
            connected: true,
        },
        Controller {
            live_id: "evdev-switch".into(),
            name: "Switch Pro Controller".into(),
            identity_kind: "Unique serial".into(),
            identity_key: Some("serial:switch-c3".into()),
            connected: true,
        },
    ];
    state.lobby.bindings = vec![
        ControllerBinding {
            key: "serial:deck-builtin".into(),
            player_id: "player-kalle".into(),
            persistent: true,
        },
        ControllerBinding {
            key: "serial:xbox-a1".into(),
            player_id: "player-alina".into(),
            persistent: true,
        },
        ControllerBinding {
            key: "serial:8bitdo-b2".into(),
            player_id: "player-mika".into(),
            persistent: true,
        },
        ControllerBinding {
            key: "serial:switch-c3".into(),
            player_id: "player-sam".into(),
            persistent: true,
        },
    ];
}

fn ambiguous_fixture(state: &mut State) {
    state.lobby.bindings.clear();
    state.lobby.controllers = vec![
        Controller {
            live_id: "event-1".into(),
            name: "Xbox Wireless Controller".into(),
            identity_kind: "No reliable serial — ambiguous".into(),
            identity_key: None,
            connected: true,
        },
        Controller {
            live_id: "event-2".into(),
            name: "Xbox Wireless Controller".into(),
            identity_kind: "No reliable serial — ambiguous".into(),
            identity_key: None,
            connected: true,
        },
    ];
}

pub fn scene_default(s: &mut State) {
    *s = State::default();
}

pub fn scene_four_players(s: &mut State) {
    *s = State::default();
    four_player_fixture(s);
    s.log("Four-player fixture: 4 remembered controllers, Automatic assigns a 2×2 grid");
}

pub fn scene_no_packs(s: &mut State) {
    *s = State::default();
    s.lobby.packs.clear();
    s.lobby.selected_pack = None;
    s.lobby.last_validation = None;
    s.log("Fixture catalog is empty — Prism discovery is deferred to M2");
}

pub fn scene_ambiguous(s: &mut State) {
    *s = State::default();
    ambiguous_fixture(s);
    s.log("Ambiguous fixture: two identical controllers without serials; no automatic assignment");
}

pub fn scene_disconnected(s: &mut State) {
    *s = State::default();
    if let Some(xbox) = s
        .lobby
        .controllers
        .iter_mut()
        .find(|c| c.live_id == "evdev-xbox")
    {
        xbox.connected = false;
    }
    s.log("Disconnected fixture: Alina's remembered controller is offline and excluded");
}

pub fn scene_warning(s: &mut State) {
    *s = State::default();
    s.lobby.select_pack("tekkit-main");
    s.log("Warning fixture: Tekkit has no Controlify metadata (nonblocking)");
}

pub fn scene_assignment(s: &mut State) {
    *s = State::default();
    s.open_assignment("player-kalle");
}

pub fn scene_assignment_conflict(s: &mut State) {
    *s = State::default();
    s.open_assignment("player-kalle");
    s.lobby.capture_fixture_press("evdev-xbox");
}

pub fn scene_running(s: &mut State) {
    *s = State::default();
    let _ = s.lobby.play_fixture();
    if let SessionState::SimulatedRunning { summary, .. } = &s.lobby.session {
        let summary = summary.clone();
        s.log(format!(
            "Play requested — FIXTURE SIMULATION started: {summary}"
        ));
    }
}

pub fn scene_launch_failure(s: &mut State) {
    *s = State::default();
    s.lobby.simulate_failure = true;
    let _ = s.lobby.play_fixture();
    if let SessionState::SimulatedFailed { message } = &s.lobby.session {
        let message = message.clone();
        s.log(format!("Play requested — {message}"));
    }
}

pub fn scene_pack_picker(s: &mut State) {
    *s = State::default();
    s.open_overlay(Overlay::PackPicker);
}

pub fn scene_settings(s: &mut State) {
    *s = State::default();
    s.open_overlay(Overlay::Settings);
}

pub fn scene_logs(s: &mut State) {
    *s = State::default();
    s.log("Selected pack Fabulously Optimized by stable ID fabulously-optimized-main");
    s.log("Layout set to Automatic");
    s.open_overlay(Overlay::Logs);
}

pub fn scene_about(s: &mut State) {
    *s = State::default();
    s.open_overlay(Overlay::About);
}
