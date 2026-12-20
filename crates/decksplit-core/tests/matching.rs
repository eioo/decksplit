//! Matching confidence, conflict, fallback and binding-key behavior.

use decksplit_core::*;

fn players() -> Vec<Player> {
    vec![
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
    ]
}

#[test]
fn binding_keys_round_trip_prefixed_and_bare_fingerprints() {
    assert_eq!(binding_key("serial", "abc"), "serial:abc".to_owned());
    assert_eq!(binding_key("port", "port:abc"), "port:abc".to_owned());
    assert_eq!(split_binding_key("serial:abc"), ("serial", "abc"));
    assert_eq!(split_binding_key("bare"), ("serial", "bare"));
}

#[test]
fn port_fallback_is_remembered_with_lower_confidence_and_warning() {
    let mut state = fixtures::lobby();
    state.players = players();
    state.controllers = vec![Controller {
        live_id: "event30".into(),
        name: "8BitDo Ultimate".into(),
        identity_kind: "USB port + model".into(),
        identity_key: Some("port:abc".into()),
        connected: true,
    }];
    state.bindings = vec![ControllerBinding {
        key: "port:abc".into(),
        player_id: "player-kalle".into(),
        persistent: true,
        label: "8BitDo Ultimate".into(),
    }];
    assert_eq!(
        state.player_match_confidence("player-kalle"),
        MatchConfidence::PortFallback
    );
    let validation = state.validate();
    assert!(validation.is_ready());
    assert!(
        validation
            .warnings
            .iter()
            .any(|warning| warning.contains("USB port + model fallback"))
    );
}

#[test]
fn one_controller_remembered_for_two_players_becomes_conflict_not_shared_input() {
    let mut state = fixtures::lobby();
    state.players = players();
    state.controllers = vec![Controller {
        live_id: "event41".into(),
        name: "Xbox Wireless Controller".into(),
        identity_kind: "Unique serial".into(),
        identity_key: Some("serial:xbox-a1".into()),
        connected: true,
    }];
    state.bindings = vec![
        ControllerBinding {
            key: "serial:xbox-a1".into(),
            player_id: "player-kalle".into(),
            persistent: true,
            label: "Xbox Wireless Controller".into(),
        },
        ControllerBinding {
            key: "serial:xbox-a1".into(),
            player_id: "player-alina".into(),
            persistent: true,
            label: "Xbox Wireless Controller".into(),
        },
    ];
    for player in ["player-kalle", "player-alina"] {
        assert_eq!(
            state.player_match_confidence(player),
            MatchConfidence::Conflict
        );
        assert!(matches!(
            state.player_controller_status(player),
            PlayerControllerStatus::Conflict { .. }
        ));
    }
    assert_eq!(state.active_slot_count(), 0);
    assert_eq!(state.match_attention_rows().len(), 2);
    assert!(!state.validate().is_ready());
}

#[test]
fn disconnected_binding_keeps_friendly_label_and_never_raw_key() {
    let mut state = fixtures::lobby();
    state.players = players();
    state.controllers.clear();
    state.bindings = vec![ControllerBinding {
        key: "serial:opaque-fingerprint-abc".into(),
        player_id: "player-kalle".into(),
        persistent: true,
        label: "Steam Deck Controller".into(),
    }];
    match state.player_controller_status("player-kalle") {
        PlayerControllerStatus::Disconnected { name, .. } => {
            assert_eq!(name, "Steam Deck Controller");
            assert!(!name.contains("opaque-fingerprint"));
        }
        other => panic!("expected disconnected, got {other:?}"),
    }
    assert_eq!(
        state.player_match_confidence("player-kalle"),
        MatchConfidence::Disconnected
    );
}

#[test]
fn ambiguous_no_identity_controller_is_not_auto_bound() {
    let mut state = fixtures::lobby();
    state.players = players();
    state.controllers = vec![Controller {
        live_id: "event1".into(),
        name: "Xbox Wireless Controller".into(),
        identity_kind: "No reliable identity — ambiguous".into(),
        identity_key: None,
        connected: true,
    }];
    state.bindings.clear();
    assert_eq!(
        state.player_match_confidence("player-kalle"),
        MatchConfidence::Ambiguous
    );
    assert_eq!(state.active_slot_count(), 0);
    assert_eq!(state.ambiguous_controllers().len(), 1);
    assert!(!state.validate().is_ready());
}
