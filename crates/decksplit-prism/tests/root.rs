use decksplit_core::geometry::LayoutChoice;
use decksplit_prism::{resolve_root, root_from_env, safe_component};

#[test]
fn root_resolution_prefers_explicit_override_then_home_default() {
    let home = std::path::Path::new("/home/deck");
    let resolved = resolve_root(Some(home), None);
    assert_eq!(resolved.root, home.join("partydeck-minecraft"));
    assert!(!resolved.from_env);

    let explicit = std::path::Path::new("/tmp/fixture-root");
    let resolved = resolve_root(Some(home), Some(explicit));
    assert_eq!(resolved.root, explicit);
    assert!(resolved.from_env);

    let empty = std::path::Path::new("");
    let resolved = resolve_root(Some(home), Some(empty));
    assert_eq!(resolved.root, home.join("partydeck-minecraft"));
    assert!(!resolved.from_env);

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
