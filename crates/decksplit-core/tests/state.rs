//! Reducer, controller matching, validation and layout integration tests.

use decksplit_core::*;

fn base() -> LobbyState {
    fixtures::lobby()
}

#[test]
fn fixture_has_remembered_and_unassigned_controllers() {
    let state = base();
    let rows = state.player_rows();
    assert_eq!(rows.len(), 2);
    assert!(matches!(
        rows[0].status,
        PlayerControllerStatus::Remembered { .. }
    ));
    assert!(matches!(
        rows[1].status,
        PlayerControllerStatus::Remembered { .. }
    ));
    // 8BitDo is connected but intentionally left unassigned.
    assert_eq!(state.unassigned_controllers().len(), 1);
    assert_eq!(state.unassigned_controllers()[0].name, "8BitDo Ultimate");
    assert_eq!(state.active_slot_count(), 2);
    assert!(state.validate().is_ready());
}

#[test]
fn pack_selection_is_by_stable_id_not_name() {
    let mut state = base();
    assert_eq!(
        state.selected_pack().unwrap().id,
        "fabulously-optimized-main"
    );
    assert!(state.select_pack("fabulously-optimized-copy"));
    assert_eq!(state.selected_pack().unwrap().minecraft, "Minecraft 26.1");
    // Same display name, different canonical ID.
    state.select_pack("tekkit-main");
    assert_eq!(state.selected_pack().unwrap().name, "Tekkit");
    assert!(!state.select_pack("does-not-exist"));
    assert_eq!(state.selected_pack().unwrap().id, "tekkit-main");
}

#[test]
fn duplicate_pack_name_warns_but_does_not_block() {
    let state = base();
    let v = state.validate();
    assert!(v.is_ready());
    assert!(v.warnings.iter().any(|w| w.contains("stable ID")));
}

#[test]
fn layout_selection_respects_supported_player_counts() {
    let mut state = base();
    assert!(state.select_layout(LayoutChoice::LeftRight).is_ok());
    assert_eq!(state.layout, LayoutChoice::LeftRight);
    assert!(state.select_layout(LayoutChoice::Automatic).is_ok());
}

#[test]
fn quick_assign_binds_first_player_without_controller_and_never_steals() {
    let mut state = base();
    // Both fixture players already have controllers; the spare 8BitDo has no available player.
    assert!(state.quick_assign_first_available("evdev-8bitdo").is_none());
    assert_eq!(state.unassigned_controllers().len(), 1);

    // Unassign Alina: the spare controller goes to the first available player.
    state.unassign_player("player-alina");
    let assigned = state
        .quick_assign_first_available("evdev-8bitdo")
        .expect("Alina is available");
    assert_eq!(assigned.player_id, "player-alina");
    assert_eq!(assigned.display_name, "Alina");
    assert_eq!(assigned.controller_name, "8BitDo Ultimate");
    assert!(assigned.persistent);
    assert!(matches!(
        state.player_controller_status("player-alina"),
        PlayerControllerStatus::Remembered { controller } if controller.live_id == "evdev-8bitdo"
    ));
    assert!(state.quick_assign_first_available("evdev-8bitdo").is_none());

    // A player with a disconnected remembered controller is also available; the explicit Start
    // press replaces the stale binding rather than assigning a later player.
    state.controllers[0].connected = false;
    state.unassign_player("player-alina");
    let assigned = state
        .quick_assign_first_available("evdev-xbox")
        .expect("Kalle's disconnected slot is available");
    assert_eq!(assigned.player_id, "player-kalle");
    assert!(matches!(
        state.player_controller_status("player-kalle"),
        PlayerControllerStatus::Remembered { controller } if controller.live_id == "evdev-xbox"
    ));

    // Identity-less controllers remain session-only when explicitly quick-assigned.
    state.bindings.clear();
    state.controllers = vec![
        Controller {
            live_id: "event-1".into(),
            name: "Generic Pad".into(),
            identity_kind: "No reliable identity — ambiguous".into(),
            identity_key: None,
            connected: true,
        },
        Controller {
            live_id: "event-2".into(),
            name: "Generic Pad".into(),
            identity_kind: "No reliable identity — ambiguous".into(),
            identity_key: None,
            connected: true,
        },
    ];
    let first = state.quick_assign_first_available("event-1").unwrap();
    assert_eq!(first.player_id, "player-kalle");
    assert!(!first.persistent);
    let second = state.quick_assign_first_available("event-2").unwrap();
    assert_eq!(second.player_id, "player-alina");
    assert!(!second.persistent);
}

#[test]
fn remembered_binding_survives_reordering_and_changed_event_nodes() {
    let mut state = base();
    // Reconnect in reverse order with different /dev/input/eventN handles.
    state.controllers = vec![
        Controller {
            live_id: "event-91".into(),
            name: "Xbox Wireless Controller".into(),
            identity_kind: "Unique serial".into(),
            identity_key: Some("serial:xbox-a1".into()),
            connected: true,
        },
        Controller {
            live_id: "event-87".into(),
            name: "Steam Deck Controller".into(),
            identity_kind: "Unique serial".into(),
            identity_key: Some("serial:deck-builtin".into()),
            connected: true,
        },
    ];
    let rows = state.player_rows();
    match &rows[0].status {
        PlayerControllerStatus::Remembered { controller } => {
            assert_eq!(controller.live_id, "event-87");
        }
        other => panic!("expected remembered, got {other:?}"),
    }
    match &rows[1].status {
        PlayerControllerStatus::Remembered { controller } => {
            assert_eq!(controller.live_id, "event-91");
        }
        other => panic!("expected remembered, got {other:?}"),
    }
}

#[test]
fn disconnected_controller_is_not_an_active_slot() {
    let mut state = base();
    state.controllers[0].connected = false;
    let rows = state.player_rows();
    assert!(matches!(
        rows[0].status,
        PlayerControllerStatus::Disconnected { .. }
    ));
    assert_eq!(state.active_slot_count(), 1);
    let v = state.validate();
    assert!(v.is_ready());
    assert!(v.warnings.iter().any(|w| w.contains("disconnected")));
}

#[test]
fn identical_controllers_without_identity_never_auto_assign() {
    let mut state = base();
    state.players = vec![
        Player {
            id: "p1".into(),
            display_name: "Kalle".into(),
            alias: "Kalle".into(),
        },
        Player {
            id: "p2".into(),
            display_name: "Alina".into(),
            alias: "Alina".into(),
        },
    ];
    state.controllers = vec![
        Controller {
            live_id: "event-1".into(),
            name: "Xbox Wireless Controller".into(),
            identity_kind: "No serial — ambiguous".into(),
            identity_key: None,
            connected: true,
        },
        Controller {
            live_id: "event-2".into(),
            name: "Xbox Wireless Controller".into(),
            identity_kind: "No serial — ambiguous".into(),
            identity_key: None,
            connected: true,
        },
    ];
    state.bindings.clear();
    assert_eq!(state.ambiguous_controllers().len(), 2);
    assert_eq!(state.active_slot_count(), 0);
    assert!(!state.validate().is_ready());
}

#[test]
fn deliberate_button_press_assigns_ambiguous_controller_for_session_only() {
    let mut state = base();
    state.controllers = vec![
        Controller {
            live_id: "event-1".into(),
            name: "Xbox Wireless Controller".into(),
            identity_kind: "No serial — ambiguous".into(),
            identity_key: None,
            connected: true,
        },
        Controller {
            live_id: "event-2".into(),
            name: "Xbox Wireless Controller".into(),
            identity_kind: "No serial — ambiguous".into(),
            identity_key: None,
            connected: true,
        },
    ];
    state.bindings.clear();
    assert!(state.begin_assignment("player-kalle"));
    assert!(state.capture_fixture_press("event-2"));
    assert!(state.confirm_assignment(false).is_ok());
    match state.player_controller_status("player-kalle") {
        PlayerControllerStatus::SessionOnly { controller } => {
            assert_eq!(controller.live_id, "event-2");
        }
        other => panic!("expected session-only, got {other:?}"),
    }
    // The other identical controller stays unassigned and is not guessed.
    assert_eq!(state.unassigned_controllers().len(), 1);
    assert_eq!(state.unassigned_controllers()[0].live_id, "event-1");
}

#[test]
fn assignment_modal_requires_capture_and_supports_cancel() {
    let mut state = base();
    assert!(state.begin_assignment("player-kalle"));
    assert!(state.confirm_assignment(false).is_err());
    assert!(state.assignment.is_some());
    state.cancel_assignment();
    assert!(state.assignment.is_none());
    // Cancelling must not alter existing bindings.
    assert_eq!(state.active_slot_count(), 2);
}

#[test]
fn assignment_prevents_duplicate_until_explicit_reassign() {
    let mut state = base();
    // Kalle tries to take Alina's connected Xbox.
    assert!(state.begin_assignment("player-kalle"));
    assert!(state.capture_fixture_press("evdev-xbox"));
    let conflict = state
        .assignment
        .as_ref()
        .unwrap()
        .captured
        .as_ref()
        .unwrap();
    assert_eq!(conflict.conflict_player.as_deref(), Some("Alina"));
    assert!(state.confirm_assignment(false).is_err());
    // Still unchanged.
    assert_eq!(state.active_slot_count(), 2);
    assert!(matches!(
        state.player_controller_status("player-alina"),
        PlayerControllerStatus::Remembered { .. }
    ));
    assert!(state.confirm_assignment(true).is_ok());
    match state.player_controller_status("player-kalle") {
        PlayerControllerStatus::Remembered { controller } => {
            assert_eq!(controller.live_id, "evdev-xbox");
        }
        other => panic!("expected reassign, got {other:?}"),
    }
    // Alina lost the controller rather than becoming a duplicate slot.
    assert!(matches!(
        state.player_controller_status("player-alina"),
        PlayerControllerStatus::Unassigned
    ));
    assert_eq!(state.active_slot_count(), 1);
}

#[test]
fn unassigning_removes_only_that_players_link() {
    let mut state = base();
    state.unassign_player("player-kalle");
    assert!(matches!(
        state.player_controller_status("player-kalle"),
        PlayerControllerStatus::Unassigned
    ));
    assert!(matches!(
        state.player_controller_status("player-alina"),
        PlayerControllerStatus::Remembered { .. }
    ));
    assert_eq!(state.active_slot_count(), 1);
}

#[test]
fn server_validation_accepts_lan_endpoint_and_rejects_bad_ports() {
    let mut state = base();
    state.set_server("");
    assert!(state.validate().is_ready());
    state.set_server("192.168.1.20:25565");
    assert!(state.validate().is_ready());
    state.set_server("minecraft.local:25565");
    assert!(state.validate().is_ready());
    state.set_server("192.168.1.20");
    assert!(!state.validate().is_ready());
    state.set_server("192.168.1.20:99999");
    assert!(!state.validate().is_ready());
    state.set_server("bad host:25565");
    assert!(!state.validate().is_ready());
    state.set_server("192.168.1.20:0");
    assert!(!state.validate().is_ready());
}

#[test]
fn alias_validation_enforces_launcher_rules() {
    assert!(validate_alias("Kalle").is_ok());
    assert!(validate_alias("A_1").is_ok());
    assert!(validate_alias("Al").is_err());
    assert!(validate_alias("this_alias_is_too_long").is_err());
    assert!(validate_alias("Kalle!").is_err());
    assert!(validate_alias("Källe").is_err());
}

#[test]
fn duplicate_aliases_block_play() {
    let mut state = base();
    state.players[1].alias = "Kalle".into();
    let v = state.validate();
    assert!(!v.is_ready());
    assert!(v.blockers.iter().any(|b| b.contains("used by both")));
}

#[test]
fn missing_controlify_is_warning_not_blocker() {
    let mut state = base();
    assert!(state.select_pack("tekkit-main"));
    let v = state.validate();
    assert!(v.is_ready());
    assert!(v.warnings.iter().any(|w| w.contains("Controlify")));
}

#[test]
fn unknown_controlify_status_is_nonblocking_warning() {
    let mut state = base();
    state.packs[0].controlify = None;
    assert!(state.select_pack("fabulously-optimized-main"));
    let v = state.validate();
    assert!(v.is_ready());
    assert!(v.blockers.is_empty());
    assert!(
        v.warnings
            .iter()
            .any(|w| w.contains("Controlify status is unknown"))
    );
}

#[test]
fn no_packs_blocks_play_and_play_does_not_run() {
    let mut state = base();
    state.packs.clear();
    state.selected_pack = None;
    let v = state.play_fixture();
    assert!(!v.is_ready());
    assert_eq!(state.session, SessionState::Idle);
}

#[test]
fn fixture_play_simulates_success_and_stop_returns_to_idle() {
    let mut state = base();
    let v = state.play_fixture();
    assert!(v.is_ready());
    match &state.session {
        SessionState::SimulatedRunning {
            slots,
            layout,
            summary,
        } => {
            assert_eq!(*slots, 2);
            assert_eq!(*layout, LayoutChoice::TopBottom);
            assert!(summary.contains("1280x400"));
        }
        other => panic!("expected simulated running, got {other:?}"),
    }
    state.stop_session();
    assert_eq!(state.session, SessionState::Idle);
}

#[test]
fn fixture_launch_failure_is_clearly_simulated() {
    let mut state = base();
    state.simulate_failure = true;
    let v = state.play_fixture();
    assert!(v.is_ready());
    match &state.session {
        SessionState::SimulatedFailed { message } => {
            assert!(message.contains("simulated"));
            assert!(message.contains("no process launched"));
        }
        other => panic!("expected failure, got {other:?}"),
    }
}

#[test]
fn invalid_configuration_never_starts_session() {
    let mut state = base();
    state.set_server("not-valid");
    state.play_fixture();
    assert_eq!(state.session, SessionState::Idle);
    assert!(
        state
            .last_validation
            .as_ref()
            .is_some_and(|v| !v.is_ready())
    );
}

#[test]
fn unstarted_base_instance_blocks_play_until_started_once() {
    let mut state = base();
    let pack = state
        .packs
        .iter_mut()
        .find(|pack| pack.id == "fabulously-optimized-main")
        .unwrap();
    pack.started = false;
    let v = state.validate();
    assert!(!v.is_ready());
    assert!(
        v.blockers
            .iter()
            .any(|blocker| blocker.contains("has never been started"))
    );
    let v = state.play_fixture();
    assert!(!v.is_ready());
    assert_eq!(state.session, SessionState::Idle);

    state.packs[0].started = true;
    assert!(state.validate().is_ready());
}
