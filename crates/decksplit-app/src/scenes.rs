//! Deterministic fixture scenes used by the Rune scene selector and headless tools.

use decksplit_core::{Controller, ControllerBinding, Player, SessionState};

use crate::model::{DetailsView, Overlay, State};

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
    state.reset_palette();
}

fn three_player_fixture(state: &mut State) {
    four_player_fixture(state);
    state.lobby.players.truncate(3);
    state.lobby.controllers.truncate(3);
    state.lobby.bindings.truncate(3);
    state.reset_palette();
}

fn one_player_fixture(state: &mut State) {
    state.lobby.players.truncate(1);
    state
        .lobby
        .bindings
        .retain(|b| b.player_id == "player-kalle");
    state.reset_palette();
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

pub fn scene_three_players(s: &mut State) {
    *s = State::default();
    three_player_fixture(s);
    s.log(
        "Three-player fixture: Automatic large left + two stacked right; fourth cell adds a player",
    );
}

pub fn scene_one_player(s: &mut State) {
    *s = State::default();
    one_player_fixture(s);
    s.log("One-player fixture: full-canvas slot with join affordance");
}

pub fn scene_no_players(s: &mut State) {
    *s = State::default();
    s.lobby.players.clear();
    s.lobby.bindings.clear();
    s.lobby.last_validation = None;
    s.reset_palette();
    s.log("Empty roster fixture: no fake player cards");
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

pub fn scene_long_names(s: &mut State) {
    *s = State::default();
    let long_pack = "Fabulously Optimized — Performance Edition with a Very Long Descriptive Name";
    for pack in &mut s.lobby.packs {
        if pack.name == "Fabulously Optimized" {
            pack.name = long_pack.into();
        }
    }
    if let Some(p) = s.lobby.players.iter_mut().find(|p| p.id == "player-kalle") {
        p.display_name = "Kalle (さくら) — Exceptionally Long Player Display Name".into();
    }
    if let Some(p) = s.lobby.players.iter_mut().find(|p| p.id == "player-alina") {
        p.display_name = "Alina — Another Very Long Unicode Display Name 名前".into();
    }
    if let Some(c) = s
        .lobby
        .controllers
        .iter_mut()
        .find(|c| c.live_id == "evdev-xbox")
    {
        c.name = "Xbox Wireless Controller — Limited Edition Long Friendly Device Name".into();
    }
    s.log("Long content fixture: long pack/player/controller names with duplicate pack names");
}

pub fn scene_left_right(s: &mut State) {
    *s = State::default();
    let _ = s
        .lobby
        .select_layout(decksplit_core::geometry::LayoutChoice::LeftRight);
    s.log("Layout set to Left / right");
}

pub fn scene_swapped(s: &mut State) {
    *s = State::default();
    let _ = s.lobby.swap_positions("player-kalle", "player-alina");
    s.log("Swapped fixture: Alina now Player 1, Kalle Player 2; colors and bindings stay with PlayerId");
}

pub fn scene_player_details(s: &mut State) {
    *s = State::default();
    s.open_player_details("player-kalle", "player.card:player-kalle");
}

pub fn scene_player_swap(s: &mut State) {
    *s = State::default();
    s.open_player_details("player-kalle", "player.card:player-kalle");
    s.overlay = Some(Overlay::PlayerDetails {
        player_id: "player-kalle".into(),
        view: DetailsView::Swap,
    });
}

pub fn scene_swap_confirm(s: &mut State) {
    *s = State::default();
    s.open_player_details("player-kalle", "player.card:player-kalle");
    s.overlay = Some(Overlay::PlayerDetails {
        player_id: "player-kalle".into(),
        view: DetailsView::SwapConfirm {
            target_id: "player-alina".into(),
        },
    });
}

pub fn scene_assignment(s: &mut State) {
    *s = State::default();
    s.open_player_details("player-kalle", "player.card:player-kalle");
    s.open_assignment_for_player("player-kalle");
}

pub fn scene_assignment_conflict(s: &mut State) {
    *s = State::default();
    s.open_player_details("player-kalle", "player.card:player-kalle");
    s.open_assignment_for_player("player-kalle");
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

pub fn scene_join(s: &mut State) {
    *s = State::default();
    s.open_overlay(Overlay::Join);
}

pub fn scene_connection(s: &mut State) {
    *s = State::default();
    s.open_overlay(Overlay::Connection);
}

pub fn scene_issues(s: &mut State) {
    *s = State::default();
    s.open_overlay(Overlay::Issues);
}

pub fn scene_open_prism(s: &mut State) {
    *s = State::default();
    s.open_overlay(Overlay::OpenPrism);
}

pub fn scene_menu(s: &mut State) {
    *s = State::default();
    s.open_overlay(Overlay::Menu);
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
