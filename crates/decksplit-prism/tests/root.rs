mod common;

use common::TempDir;
use decksplit_core::geometry::LayoutChoice;
use decksplit_prism::{migrate_legacy_default_root, resolve_root, root_from_env, safe_component};
use std::fs;

#[test]
fn root_resolution_prefers_explicit_override_then_executable_directory_default() {
    let exe = std::path::Path::new("/home/deck/Applications/DeckSplit/decksplit-app");
    let resolved = resolve_root(Some(exe), None);
    assert_eq!(
        resolved.root,
        std::path::Path::new("/home/deck/Applications/DeckSplit/data")
    );
    assert!(!resolved.from_env);

    let explicit = std::path::Path::new("/tmp/fixture-root");
    let resolved = resolve_root(Some(exe), Some(explicit));
    assert_eq!(resolved.root, explicit);
    assert!(resolved.from_env);

    let empty = std::path::Path::new("");
    let resolved = resolve_root(Some(exe), Some(empty));
    assert_eq!(
        resolved.root,
        std::path::Path::new("/home/deck/Applications/DeckSplit/data")
    );
    assert!(!resolved.from_env);

    // Bare executable names and unavailable executable paths fall back to `./data`.
    let resolved = resolve_root(Some(std::path::Path::new("decksplit-app")), None);
    assert_eq!(resolved.root, std::path::PathBuf::from("./data"));
    let resolved = resolve_root(None, None);
    assert_eq!(resolved.root, std::path::PathBuf::from("./data"));
}

#[test]
fn legacy_default_root_is_migrated_without_overwriting_new_or_following_symlinks() {
    let temp = TempDir::new("legacy-root");
    let base = temp.path();
    let exe = base.join("decksplit-app");
    let legacy = base.join("partydeck-minecraft");
    fs::create_dir_all(legacy.join("PrismLauncher/instances/Fabulously Optimized")).unwrap();
    fs::write(
        legacy.join("PrismLauncher/prismlauncher.cfg"),
        b"Accounts=keep\n",
    )
    .unwrap();
    fs::write(legacy.join("decksplit-native.json"), b"{}\n").unwrap();

    let moved = migrate_legacy_default_root(Some(&exe))
        .expect("migration succeeds")
        .expect("legacy root moved");
    assert_eq!(moved.0, legacy);
    assert_eq!(moved.1, base.join("data"));
    assert!(!legacy.exists());
    assert_eq!(
        fs::read(base.join("data/PrismLauncher/prismlauncher.cfg")).unwrap(),
        b"Accounts=keep\n"
    );
    assert_eq!(
        fs::read(base.join("data/decksplit-native.json")).unwrap(),
        b"{}\n"
    );
    assert!(
        migrate_legacy_default_root(Some(&exe))
            .expect("second call is a no-op")
            .is_none()
    );

    // Existing new default wins; legacy folder is left untouched.
    fs::create_dir_all(&legacy).unwrap();
    fs::write(legacy.join("keep.txt"), b"old").unwrap();
    assert!(migrate_legacy_default_root(Some(&exe)).unwrap().is_none());
    assert_eq!(fs::read(legacy.join("keep.txt")).unwrap(), b"old");
    assert!(base.join("data").is_dir());

    // Symlinked legacy roots are not followed or renamed.
    let second = TempDir::new("legacy-symlink");
    let exe2 = second.path().join("decksplit-app");
    let target = second.path().join("real-data");
    fs::create_dir_all(&target).unwrap();
    fs::write(target.join("keep.txt"), b"real").unwrap();
    std::os::unix::fs::symlink(&target, second.path().join("partydeck-minecraft")).unwrap();
    assert!(migrate_legacy_default_root(Some(&exe2)).unwrap().is_none());
    assert!(second.path().join("partydeck-minecraft").is_symlink());
    assert!(!second.path().join("data").exists());
}

#[test]
fn safe_component_rejects_traversal_and_separators() {
    assert!(safe_component("fabulously-optimized-main"));
    assert!(safe_component("a b"));
    assert!(!safe_component(""));
    assert!(!safe_component("."));
    assert!(!safe_component(".."));
    assert!(!safe_component("../escape"));
    assert!(!safe_component("a/b"));
    assert!(!safe_component("a\\b"));
    assert!(!safe_component("a\0b"));
}

#[test]
fn layout_choice_serde_round_trip_is_stable() {
    // Native preferences serialize layout strings rather than display labels.
    let json = serde_json::to_string(&LayoutChoice::LeftRight).unwrap();
    assert_eq!(json, "\"left_right\"");
    let parsed: LayoutChoice = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed, LayoutChoice::LeftRight);
    // root_from_env is only checked for non-panicking use; tests do not mutate process env.
    let _ = root_from_env();
}
