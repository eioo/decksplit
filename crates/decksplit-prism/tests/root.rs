use decksplit_core::geometry::LayoutChoice;
use decksplit_prism::{resolve_root, root_from_env, safe_component};

#[test]
fn root_resolution_prefers_explicit_override_then_executable_directory_default() {
    let exe = std::path::Path::new("/home/deck/Applications/DeckSplit/decksplit-app");
    let resolved = resolve_root(Some(exe), None);
    assert_eq!(
        resolved.root,
        std::path::Path::new("/home/deck/Applications/DeckSplit/partydeck-minecraft")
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
        std::path::Path::new("/home/deck/Applications/DeckSplit/partydeck-minecraft")
    );
    assert!(!resolved.from_env);

    // Bare executable names and unavailable executable paths fall back to `./partydeck-minecraft`.
    let resolved = resolve_root(Some(std::path::Path::new("decksplit-app")), None);
    assert_eq!(
        resolved.root,
        std::path::PathBuf::from("./partydeck-minecraft")
    );
    let resolved = resolve_root(None, None);
    assert_eq!(
        resolved.root,
        std::path::PathBuf::from("./partydeck-minecraft")
    );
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
