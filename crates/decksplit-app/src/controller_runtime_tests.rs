use super::*;
use crate::model::{State, on_window_focus};
use decksplit_core::PlayerControllerStatus;
use decksplit_platform::load_fixture;

fn fixture(name: &str) -> ControllerSnapshot {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/controllers")
        .join(name);
    load_fixture(&path).expect("valid controller fixture")
}

fn live_state() -> State {
    let mut state = State::default();
    state.catalog.mode = CatalogMode::Live;
    state.controllers = ControllersUi::with_source(ControllerSource::Host);
    state.lobby.controllers.clear();
    state.lobby.bindings.clear();
    state
}

fn seed_bindings(state: &mut State) {
    state.lobby.bindings = vec![
        ControllerBinding {
            key: "serial:c284db91362aaf455c1974812f06d18d33fa574f1d1142d6eea5744039e07805".into(),
            player_id: "player-kalle".into(),
            persistent: true,
            label: "Steam Deck Controller".into(),
        },
        ControllerBinding {
            key: "serial:80d30d7e543e5d09cf036d39b7a662b772b026b0b229e3cd65c782899f879085".into(),
            player_id: "player-alina".into(),
            persistent: true,
            label: "Xbox Wireless Controller".into(),
        },
    ];
}

#[test]
fn replay_snapshot_remembers_controllers_by_fingerprint_across_reorder_and_hotplug() {
    let mut state = live_state();
    seed_bindings(&mut state);
    assert!(state.apply_controller_snapshot(fixture("m3-live.json")));
    assert_eq!(state.lobby.active_slot_count(), 2);
    match state.lobby.player_controller_status("player-kalle") {
        PlayerControllerStatus::Remembered { controller } => {
            assert_eq!(controller.live_id, "event10");
        }
        other => panic!("expected remembered, got {other:?}"),
    }

    state.apply_controller_snapshot(fixture("reordered-reconnect.json"));
    match state.lobby.player_controller_status("player-alina") {
        PlayerControllerStatus::Remembered { controller } => {
            assert_eq!(controller.live_id, "event41");
            assert_eq!(controller.name, "Xbox Wireless Controller");
        }
        other => panic!("expected remembered after reorder, got {other:?}"),
    }
    match state.lobby.player_controller_status("player-kalle") {
        PlayerControllerStatus::Remembered { controller } => {
            assert_eq!(controller.live_id, "event42");
        }
        other => panic!("expected remembered after reorder, got {other:?}"),
    }

    state.apply_controller_snapshot(ControllerSnapshot::default());
    assert!(matches!(
        state.lobby.player_controller_status("player-alina"),
        PlayerControllerStatus::Disconnected { name, .. } if name == "Xbox Wireless Controller"
    ));
    assert_eq!(state.lobby.active_slot_count(), 0);

    state.apply_controller_snapshot(fixture("reordered-reconnect.json"));
    assert_eq!(state.lobby.active_slot_count(), 2);
}

#[test]
fn virtual_duplicate_is_ignored_and_ambiguous_devices_stay_unassigned() {
    let mut state = live_state();
    seed_bindings(&mut state);
    state.apply_controller_snapshot(fixture("virtual-duplicate.json"));
    assert_eq!(state.lobby.controllers.len(), 1);
    assert_eq!(state.controllers.ignored_virtual, 1);
    assert_eq!(state.lobby.active_slot_count(), 1);

    state.lobby.bindings.clear();
    state.apply_controller_snapshot(fixture("identical-no-serial.json"));
    assert_eq!(state.lobby.controllers.len(), 2);
    assert!(
        state
            .lobby
            .controllers
            .iter()
            .all(|c| c.identity_key.is_none())
    );
    assert_eq!(state.lobby.active_slot_count(), 0);
    assert_eq!(state.lobby.ambiguous_controllers().len(), 2);
}

#[test]
fn port_fallback_and_conflicting_stored_bindings_surface_in_core_status() {
    let mut state = live_state();
    state.lobby.bindings = vec![ControllerBinding {
        key: "port:503874df21c0773a640f703e484f4d81772caa0bd4809f93d2f85d3abd397b1d".into(),
        player_id: "player-kalle".into(),
        persistent: true,
        label: "8BitDo Ultimate".into(),
    }];
    state.apply_controller_snapshot(fixture("port-fallback.json"));
    assert!(matches!(
        state.lobby.player_controller_status("player-kalle"),
        PlayerControllerStatus::Remembered { .. }
    ));
    assert!(
        state
            .lobby
            .validate()
            .warnings
            .iter()
            .any(|warning| warning.contains("USB port + model fallback"))
    );

    let mut conflict = live_state();
    conflict.lobby.bindings = vec![
        ControllerBinding {
            key: "serial:c284db91362aaf455c1974812f06d18d33fa574f1d1142d6eea5744039e07805".into(),
            player_id: "player-kalle".into(),
            persistent: true,
            label: "Steam Deck Controller".into(),
        },
        ControllerBinding {
            key: "serial:c284db91362aaf455c1974812f06d18d33fa574f1d1142d6eea5744039e07805".into(),
            player_id: "player-alina".into(),
            persistent: true,
            label: "Steam Deck Controller".into(),
        },
    ];
    conflict.apply_controller_snapshot(fixture("m3-live.json"));
    assert!(matches!(
        conflict.lobby.player_controller_status("player-kalle"),
        PlayerControllerStatus::Conflict { .. }
    ));
    assert!(matches!(
        conflict.lobby.player_controller_status("player-alina"),
        PlayerControllerStatus::Conflict { .. }
    ));
    assert!(!conflict.lobby.validate().is_ready());
}

#[test]
fn live_preferences_round_trip_players_and_fingerprints_not_raw_serial() {
    let mut state = live_state();
    let prefs = NativePreferences {
        players: vec![
            NativePlayer {
                id: "player-kalle".into(),
                display_name: "Kalle".into(),
                offline_alias: "Kalle".into(),
            },
            NativePlayer {
                id: "player-alina".into(),
                display_name: "Alina".into(),
                offline_alias: "Alina".into(),
            },
        ],
        controller_bindings: vec![NativeControllerBinding {
            fingerprint_kind: "serial".into(),
            fingerprint: "c284db91362aaf455c1974812f06d18d33fa574f1d1142d6eea5744039e07805".into(),
            player_id: "player-kalle".into(),
            label: "Steam Deck Controller".into(),
        }],
        ..NativePreferences::default()
    };
    state.apply_live_preferences_identity(&prefs);
    state.apply_controller_snapshot(fixture("m3-live.json"));
    assert_eq!(state.lobby.active_slot_count(), 1);
    state.sync_identity_preferences();
    assert_eq!(state.catalog.prefs.players.len(), 2);
    assert_eq!(state.catalog.prefs.controller_bindings.len(), 1);
    assert_eq!(
        state.catalog.prefs.controller_bindings[0].label,
        "Steam Deck Controller"
    );
    assert!(
        !state.catalog.prefs.controller_bindings[0]
            .fingerprint
            .contains("deck-builtin-serial")
    );
}

fn push_input(state: &mut State, live_id: &str, signal: decksplit_platform::input::PadSignal) {
    let Ok(mut inbox) = state.controllers.inbox.lock() else {
        panic!("inbox lock");
    };
    inbox.inputs.push_back(decksplit_platform::PadInputEvent {
        live_id: live_id.into(),
        signal,
    });
}

#[test]
fn capture_consumes_new_press_and_ignores_held_repeat_and_release() {
    let mut state = live_state();
    state.controllers.started = true;
    seed_bindings(&mut state);
    state.apply_controller_snapshot(fixture("m3-live.json"));
    state.open_player_details("player-kalle", "player.card:player-kalle");
    assert!(state.open_assignment_for_player("player-kalle"));
    assert!(state.live_capture_waiting());
    let mut tx = Tx::default();
    let south = decksplit_platform::input::PadSignal::Button {
        button: decksplit_platform::input::PadButton::South,
        pressed: true,
    };
    push_input(&mut state, "event10", south.clone());
    assert!(poll_controllers(&mut state, 1.0, &mut tx));
    let flow = state.lobby.assignment.as_ref().expect("assignment flow");
    assert_eq!(
        flow.captured
            .as_ref()
            .map(|captured| captured.live_id.as_str()),
        Some("event10")
    );
    assert!(!state.live_capture_waiting());
    assert!(matches!(
        state.overlay,
        Some(Overlay::PlayerDetails {
            view: DetailsView::Assign,
            ..
        })
    ));

    // A held repeat value (decoded as pressed=true by the platform layer) must not activate
    // Confirm/Back or start another capture.
    push_input(&mut state, "event10", south);
    poll_controllers(&mut state, 1.02, &mut tx);
    assert!(matches!(
        state.overlay,
        Some(Overlay::PlayerDetails {
            view: DetailsView::Assign,
            ..
        })
    ));
    assert_eq!(
        state
            .lobby
            .assignment
            .as_ref()
            .and_then(|flow| flow.captured.as_ref())
            .map(|captured| captured.live_id.as_str()),
        Some("event10")
    );

    push_input(
        &mut state,
        "event10",
        decksplit_platform::input::PadSignal::Button {
            button: decksplit_platform::input::PadButton::South,
            pressed: false,
        },
    );
    poll_controllers(&mut state, 1.04, &mut tx);
    assert!(matches!(
        state.overlay,
        Some(Overlay::PlayerDetails {
            view: DetailsView::Assign,
            ..
        })
    ));
}

fn push_button(
    state: &mut State,
    live_id: &str,
    button: decksplit_platform::input::PadButton,
    pressed: bool,
) {
    push_input(
        state,
        live_id,
        decksplit_platform::input::PadSignal::Button { button, pressed },
    );
}

#[test]
fn start_button_quick_assigns_connected_controller_to_first_available_player() {
    let root = std::env::temp_dir().join(format!("decksplit-start-quick-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let mut state = live_state();
    state.catalog = crate::catalog::CatalogUi::live(root.clone(), "--root");
    state.catalog.prefs.players = vec![
        NativePlayer {
            id: "player-kalle".into(),
            display_name: "Kalle".into(),
            offline_alias: "Kalle".into(),
        },
        NativePlayer {
            id: "player-alina".into(),
            display_name: "Alina".into(),
            offline_alias: "Alina".into(),
        },
    ];
    state.controllers.prefs_applied = true;
    state.controllers.started = true;
    state.lobby.bindings = vec![ControllerBinding {
        key: "serial:c284db91362aaf455c1974812f06d18d33fa574f1d1142d6eea5744039e07805".into(),
        player_id: "player-kalle".into(),
        persistent: true,
        label: "Steam Deck Controller".into(),
    }];
    state.apply_controller_snapshot(fixture("m3-live.json"));
    let mut tx = Tx::default();
    push_button(
        &mut state,
        "event11",
        decksplit_platform::input::PadButton::Start,
        true,
    );
    assert!(poll_controllers(&mut state, 1.0, &mut tx));
    match state.lobby.player_controller_status("player-alina") {
        PlayerControllerStatus::Remembered { controller } => {
            assert_eq!(controller.live_id, "event11");
        }
        other => panic!("expected Alina to receive Xbox controller, got {other:?}"),
    }
    assert!(
        state
            .events
            .iter()
            .any(|line| line.contains("Start pressed: assigned Xbox Wireless Controller to Alina"))
    );
    let saved = decksplit_prism::load_preferences(&root)
        .expect("load saved prefs")
        .expect("prefs file exists");
    assert!(
        saved
            .controller_bindings
            .iter()
            .any(|binding| binding.player_id == "player-alina"
                && binding.label == "Xbox Wireless Controller")
    );

    // Start does not steal an already assigned controller or hijack an open modal.
    push_button(
        &mut state,
        "event11",
        decksplit_platform::input::PadButton::Start,
        false,
    );
    poll_controllers(&mut state, 1.05, &mut tx);
    let before = state.events.len();
    push_button(
        &mut state,
        "event10",
        decksplit_platform::input::PadButton::Start,
        true,
    );
    poll_controllers(&mut state, 1.1, &mut tx);
    assert_eq!(
        state.events.len(),
        before,
        "assigned controller Start is a no-op"
    );
    push_button(
        &mut state,
        "event10",
        decksplit_platform::input::PadButton::Start,
        false,
    );
    poll_controllers(&mut state, 1.15, &mut tx);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn start_quick_connect_does_not_hijack_assignment_capture() {
    let mut state = live_state();
    state.controllers.started = true;
    seed_bindings(&mut state);
    state.apply_controller_snapshot(fixture("m3-live.json"));
    state.open_player_details("player-alina", "player.card:player-alina");
    assert!(state.open_assignment_for_player("player-alina"));
    let mut tx = Tx::default();
    push_button(
        &mut state,
        "event10",
        decksplit_platform::input::PadButton::Start,
        true,
    );
    assert!(poll_controllers(&mut state, 1.0, &mut tx));
    // Capture grabs the pressed controller for the modal's player instead of quick assigning.
    assert_eq!(
        state
            .lobby
            .assignment
            .as_ref()
            .and_then(|flow| flow.captured.as_ref())
            .map(|capture| capture.live_id.as_str()),
        Some("event10")
    );
    assert!(!state.live_capture_waiting());
}

#[test]
fn controller_input_is_ignored_while_window_unfocused_and_resumes_on_focus() {
    let mut state = live_state();
    state.controllers.started = true;
    seed_bindings(&mut state);
    state.apply_controller_snapshot(fixture("m3-live.json"));
    state
        .lobby
        .bindings
        .retain(|binding| binding.player_id != "player-alina");
    let mut tx = Tx::default();
    on_window_focus(&mut state, false, &mut tx);
    assert!(!state.window_focused);
    push_button(
        &mut state,
        "event11",
        decksplit_platform::input::PadButton::Start,
        true,
    );
    assert!(!poll_controllers(&mut state, 1.0, &mut tx));
    assert!(
        state
            .lobby
            .bindings
            .iter()
            .all(|binding| binding.player_id != "player-alina"),
        "Start must not assign while the window is unfocused"
    );
    push_button(
        &mut state,
        "event11",
        decksplit_platform::input::PadButton::Start,
        false,
    );
    on_window_focus(&mut state, true, &mut tx);
    assert!(state.window_focused);
    push_button(
        &mut state,
        "event11",
        decksplit_platform::input::PadButton::Start,
        true,
    );
    assert!(poll_controllers(&mut state, 2.0, &mut tx));
    assert!(
        state
            .lobby
            .bindings
            .iter()
            .any(|binding| binding.player_id == "player-alina")
    );
}

#[test]
fn nav_back_priority_steps_subviews_before_closing_and_refresh_is_context_scoped() {
    let mut state = State::default();
    let mut tx = Tx::default();
    state.open_player_details("player-kalle", "player.card:player-kalle");
    state.overlay = Some(Overlay::PlayerDetails {
        player_id: "player-kalle".into(),
        view: DetailsView::Assign,
    });
    state.lobby.begin_assignment("player-kalle");
    assert_eq!(state.focus_scope(), "player-details-dialog");
    assert!(state.apply_nav_action(NavAction::Back, &mut tx));
    assert!(matches!(
        state.overlay,
        Some(Overlay::PlayerDetails {
            view: DetailsView::Main,
            ..
        })
    ));
    assert!(state.lobby.assignment.is_none());
    assert!(state.apply_nav_action(NavAction::Back, &mut tx));
    assert!(state.overlay.is_none());
    assert_eq!(state.focus_scope(), "root");

    state.open_overlay(Overlay::PackPicker);
    let before = state.events.len();
    assert!(state.apply_nav_action(NavAction::Refresh, &mut tx));
    assert!(state.events.len() > before);
    state.open_overlay(Overlay::Settings);
    let before = state.events.len();
    assert!(!state.apply_nav_action(NavAction::Refresh, &mut tx));
    assert_eq!(state.events.len(), before);

    // Back stops a simulated session when no modal is open.
    state = State::default();
    let _ = state.lobby.play_fixture();
    assert!(matches!(
        state.lobby.session,
        SessionState::SimulatedRunning { .. }
    ));
    assert!(state.apply_nav_action(NavAction::Back, &mut tx));
    assert!(matches!(state.lobby.session, SessionState::Idle));
}
