mod common;

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::sync::{Arc, Barrier};

use common::{TempDir, write};
use decksplit_core::geometry::LayoutChoice;
use decksplit_prism::{
    NATIVE_PREFERENCES_FILE, NATIVE_SCHEMA_VERSION, NativeControllerBinding, NativePlayer,
    NativePreferences, PackPreference, PrefsError, load_preferences, save_preferences,
};

fn sample_prefs() -> NativePreferences {
    let mut pack_preferences = BTreeMap::new();
    pack_preferences.insert(
        "pack-b".to_string(),
        PackPreference {
            layout: LayoutChoice::LeftRight,
            server: Some("192.168.1.50:25565".into()),
        },
    );
    pack_preferences.insert(
        "pack-a".to_string(),
        PackPreference {
            layout: LayoutChoice::Automatic,
            server: None,
        },
    );
    NativePreferences {
        schema_version: NATIVE_SCHEMA_VERSION,
        last_base_id: Some("pack-a".into()),
        players: vec![NativePlayer {
            id: "player-kalle".into(),
            display_name: "Kalle".into(),
            offline_alias: "Kalle".into(),
        }],
        controller_bindings: vec![NativeControllerBinding {
            fingerprint_kind: "serial".into(),
            fingerprint: "opaque".into(),
            player_id: "player-kalle".into(),
            label: "Kalle's controller".into(),
        }],
        pack_preferences,
    }
}

#[test]
fn missing_preferences_are_absent_and_save_round_trips_atomically() {
    let temp = TempDir::new("prefs-roundtrip");
    let root = temp.path();
    assert_eq!(load_preferences(root).unwrap(), None);

    let prefs = sample_prefs();
    save_preferences(root, &prefs).unwrap();
    let path = root.join(NATIVE_PREFERENCES_FILE);
    let meta = fs::symlink_metadata(&path).unwrap();
    assert_eq!(meta.permissions().mode() & 0o777, 0o600);
    let raw = fs::read_to_string(&path).unwrap();
    assert!(raw.ends_with('\n'));
    assert_eq!(load_preferences(root).unwrap(), Some(prefs));

    let leftovers: Vec<_> = fs::read_dir(root)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".tmp"))
        .collect();
    assert!(
        leftovers.is_empty(),
        "temp files left behind: {leftovers:?}"
    );
}

#[test]
fn never_overwrites_invalid_or_newer_schema_preferences() {
    let temp = TempDir::new("prefs-invalid");
    let root = temp.path();
    let path = root.join(NATIVE_PREFERENCES_FILE);

    for raw in [
        b"{broken".as_slice(),
        br#"{"schema_version":2,"last_base_id":null,"players":[],"controller_bindings":[],"pack_preferences":{}}"#,
    ] {
        write(&path, raw);
        assert!(load_preferences(root).is_err());
        let err = save_preferences(root, &sample_prefs()).unwrap_err();
        assert!(matches!(err, PrefsError::WouldOverwriteInvalid(_)));
        assert_eq!(fs::read(&path).unwrap(), raw);
    }
    assert!(matches!(
        load_preferences(root).unwrap_err(),
        PrefsError::UnsupportedSchema { found: 2 }
    ));

    let raw = br#"{"schema_version":1,"last_base_id":null,"players":[],"controller_bindings":[],"pack_preferences":{},"extra":true}"#;
    write(&path, raw);
    assert!(load_preferences(root).is_err());
    assert!(matches!(
        save_preferences(root, &sample_prefs()),
        Err(PrefsError::WouldOverwriteInvalid(_))
    ));
    assert_eq!(fs::read(&path).unwrap(), raw);
}

#[test]
fn validates_aliases_servers_ids_and_bindings() {
    let temp = TempDir::new("prefs-validate");
    let root = temp.path();

    let mut bad_server = sample_prefs();
    bad_server
        .pack_preferences
        .get_mut("pack-a")
        .unwrap()
        .server = Some("bad host".into());
    assert!(matches!(
        save_preferences(root, &bad_server),
        Err(PrefsError::Invalid(_))
    ));

    let mut traversal_key = sample_prefs();
    traversal_key
        .pack_preferences
        .insert("../escape".into(), PackPreference::default());
    assert!(matches!(
        save_preferences(root, &traversal_key),
        Err(PrefsError::Invalid(_))
    ));

    let mut traversal_last = sample_prefs();
    traversal_last.last_base_id = Some("a/b".into());
    assert!(matches!(
        save_preferences(root, &traversal_last),
        Err(PrefsError::Invalid(_))
    ));

    let mut bad_alias = sample_prefs();
    bad_alias.players[0].offline_alias = "bad alias!".into();
    assert!(matches!(
        save_preferences(root, &bad_alias),
        Err(PrefsError::Invalid(_))
    ));

    let mut duplicate_alias = sample_prefs();
    duplicate_alias.players.push(NativePlayer {
        id: "player-two".into(),
        display_name: "Two".into(),
        offline_alias: "kalle".into(),
    });
    assert!(matches!(
        save_preferences(root, &duplicate_alias),
        Err(PrefsError::Invalid(_))
    ));

    let mut unknown_player = sample_prefs();
    unknown_player.controller_bindings[0].player_id = "missing".into();
    assert!(matches!(
        save_preferences(root, &unknown_player),
        Err(PrefsError::Invalid(_))
    ));

    let mut duplicate_binding = sample_prefs();
    duplicate_binding
        .controller_bindings
        .push(NativeControllerBinding {
            fingerprint_kind: "serial".into(),
            fingerprint: "opaque".into(),
            player_id: "player-kalle".into(),
            label: String::new(),
        });
    assert!(matches!(
        save_preferences(root, &duplicate_binding),
        Err(PrefsError::Invalid(_))
    ));

    // The same fingerprint on two players loads and surfaces a matching conflict in core.
    let mut shared_binding = sample_prefs();
    shared_binding.players.push(NativePlayer {
        id: "player-alina".into(),
        display_name: "Alina".into(),
        offline_alias: "Alina".into(),
    });
    shared_binding
        .controller_bindings
        .push(NativeControllerBinding {
            fingerprint_kind: "serial".into(),
            fingerprint: "opaque".into(),
            player_id: "player-alina".into(),
            label: "Shared controller".into(),
        });
    save_preferences(root, &shared_binding).unwrap();
    assert_eq!(load_preferences(root).unwrap(), Some(shared_binding));
}

#[test]
fn rejects_symlinks_and_missing_roots_without_touching_targets() {
    let temp = TempDir::new("prefs-symlink");
    let root = temp.path();
    let target = TempDir::new("prefs-target");
    let target_file = target.path().join("target.json");
    write(&target_file, b"sentinel");
    symlink(&target_file, root.join(NATIVE_PREFERENCES_FILE)).unwrap();
    assert!(matches!(
        load_preferences(root),
        Err(PrefsError::UnsafePath { .. })
    ));
    assert!(matches!(
        save_preferences(root, &sample_prefs()),
        Err(PrefsError::UnsafePath { .. })
    ));
    assert_eq!(fs::read(&target_file).unwrap(), b"sentinel");

    let lock_temp = TempDir::new("prefs-lock-symlink");
    symlink(
        &target_file,
        lock_temp.path().join(".decksplit-native.lock"),
    )
    .unwrap();
    assert!(matches!(
        save_preferences(lock_temp.path(), &sample_prefs()),
        Err(PrefsError::UnsafePath { .. })
    ));
    assert_eq!(fs::read(&target_file).unwrap(), b"sentinel");

    let missing = TempDir::new("prefs-missing").path().join("absent");
    assert!(matches!(
        save_preferences(&missing, &sample_prefs()),
        Err(PrefsError::RootMissing(_))
    ));
    assert!(!missing.exists(), "save must not create the root");
}

#[test]
fn concurrent_saves_stay_valid_and_leave_no_temp_files() {
    let temp = TempDir::new("prefs-concurrent");
    let root = temp.path().to_path_buf();
    let workers = 6;
    let barrier = Arc::new(Barrier::new(workers));
    let mut handles = Vec::new();
    for index in 0..workers {
        let root = root.clone();
        let barrier = Arc::clone(&barrier);
        handles.push(std::thread::spawn(move || {
            let mut prefs = sample_prefs();
            prefs.last_base_id = Some(format!("pack-{index}"));
            barrier.wait();
            save_preferences(&root, &prefs).unwrap();
        }));
    }
    for handle in handles {
        handle.join().unwrap();
    }
    let loaded = load_preferences(&root).unwrap().expect("preferences file");
    assert!(loaded.last_base_id.as_deref().unwrap().starts_with("pack-"));
    let leftovers: Vec<_> = fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".tmp"))
        .collect();
    assert!(leftovers.is_empty());
}

#[test]
fn saving_preferences_never_modifies_legacy_v4_state() {
    let temp = TempDir::new("prefs-legacy");
    let root = temp.path();
    let legacy = br#"{"schema":4,"packs":{"base":{"players":{"Kalle":{"id":"decksplit-abc"}}}}}"#;
    write(&root.join("decksplit-v4.json"), legacy);
    save_preferences(root, &sample_prefs()).unwrap();
    assert_eq!(fs::read(root.join("decksplit-v4.json")).unwrap(), legacy);
}
