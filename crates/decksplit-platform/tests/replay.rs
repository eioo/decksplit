//! Labeled replay fixture coverage for controller grouping, evidence and ambiguity.

use std::path::{Path, PathBuf};

use decksplit_platform::{ControllerSnapshot, DeviceClass, load_fixture};

fn fixture(name: &str) -> ControllerSnapshot {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/controllers")
        .join(name);
    load_fixture(&path).unwrap_or_else(|error| panic!("{name}: {error}"))
}

#[test]
fn live_fixture_hashes_serials_and_keeps_builtin_deck_distinct_from_steam_input() {
    let snapshot = fixture("m3-live.json");
    assert_eq!(
        snapshot.controllers.len(),
        2,
        "issues: {:?}",
        snapshot.issues
    );
    let deck = snapshot
        .controllers
        .iter()
        .find(|controller| controller.name == "Steam Deck Controller")
        .unwrap();
    assert_eq!(deck.live_id, "event10");
    assert!(!deck.steam_input);
    assert!(!deck.virtual_device);
    let evidence = deck.identity.as_ref().unwrap();
    assert_eq!(evidence.kind, "serial");
    assert_eq!(evidence.label, "Unique serial");
    assert_eq!(evidence.confidence, 100);
    assert_eq!(
        evidence.fingerprint,
        "c284db91362aaf455c1974812f06d18d33fa574f1d1142d6eea5744039e07805"
    );
    let xbox = snapshot
        .controllers
        .iter()
        .find(|controller| controller.name == "Xbox Wireless Controller")
        .unwrap();
    assert_eq!(
        xbox.identity.as_ref().unwrap().fingerprint,
        "80d30d7e543e5d09cf036d39b7a662b772b026b0b229e3cd65c782899f879085"
    );
}

#[test]
fn identical_controllers_without_serial_stay_ambiguous_and_share_model_hint() {
    let snapshot = fixture("identical-no-serial.json");
    assert_eq!(snapshot.controllers.len(), 2);
    assert!(snapshot.controllers.iter().all(|c| c.identity.is_none()));
    assert_eq!(
        snapshot.controllers[0].model_hint,
        snapshot.controllers[1].model_hint
    );
}

#[test]
fn identical_models_with_distinct_serials_and_grouped_interfaces_identify_uniquely() {
    let snapshot = fixture("identical-serials.json");
    assert_eq!(
        snapshot.controllers.len(),
        2,
        "issues: {:?}",
        snapshot.issues
    );
    let grouped = snapshot
        .controllers
        .iter()
        .find(|controller| controller.live_id == "event20")
        .unwrap();
    assert_eq!(grouped.name, "Xbox Wireless Controller");
    assert_eq!(grouped.interfaces.len(), 2);
    assert!(
        grouped
            .interfaces
            .iter()
            .any(|interface| interface.class == DeviceClass::Keyboard)
    );
    assert_eq!(grouped.hidraw_paths, vec!["/dev/hidraw7"]);
    assert_eq!(grouped.js_paths, vec!["/dev/input/js0"]);
    let fingerprints: Vec<_> = snapshot
        .controllers
        .iter()
        .map(|controller| controller.identity.as_ref().unwrap().fingerprint.clone())
        .collect();
    assert_ne!(fingerprints[0], fingerprints[1]);
}

#[test]
fn reconnect_on_new_event_nodes_reorders_the_same_identities() {
    let live = fixture("m3-live.json");
    let reordered = fixture("reordered-reconnect.json");
    let live_keys: Vec<_> = live
        .controllers
        .iter()
        .map(|c| c.identity.as_ref().unwrap().key())
        .collect();
    let reordered_keys: Vec<_> = reordered
        .controllers
        .iter()
        .map(|c| c.identity.as_ref().unwrap().key())
        .collect();
    assert_eq!(live_keys, reordered_keys);
    let live_ids: Vec<_> = reordered
        .controllers
        .iter()
        .map(|c| c.live_id.as_str())
        .collect();
    assert!(live_ids.contains(&"event41") && live_ids.contains(&"event42"));
    assert!(
        live.controllers
            .iter()
            .all(|c| !live_ids.contains(&c.live_id.as_str()))
    );
}

#[test]
fn virtual_duplicate_is_classified_and_bt_identity_and_port_fallback_have_expected_confidence() {
    let virtual_dup = fixture("virtual-duplicate.json");
    assert_eq!(virtual_dup.controllers.len(), 2);
    assert_eq!(
        virtual_dup
            .controllers
            .iter()
            .filter(|controller| controller.virtual_device && controller.steam_input)
            .count(),
        1
    );
    assert_eq!(
        virtual_dup
            .controllers
            .iter()
            .filter(|controller| !controller.virtual_device && !controller.steam_input)
            .count(),
        1
    );

    let bluetooth = fixture("bluetooth-identity.json");
    let evidence = bluetooth.controllers[0].identity.as_ref().unwrap();
    assert_eq!(evidence.kind, "unique");
    assert_eq!(evidence.label, "Bluetooth identity");
    assert_eq!(evidence.confidence, 100);
    assert_eq!(
        evidence.fingerprint,
        "ad7399515e157fe13f80fc3787c3d1c1157791f3cb812407a74f20a9d1f122a5"
    );

    let port = fixture("port-fallback.json");
    let evidence = port.controllers[0].identity.as_ref().unwrap();
    assert_eq!(evidence.kind, "port");
    assert_eq!(evidence.label, "USB port + model");
    assert_eq!(evidence.confidence, 60);
    assert_eq!(
        evidence.fingerprint,
        "503874df21c0773a640f703e484f4d81772caa0bd4809f93d2f85d3abd397b1d"
    );
}
