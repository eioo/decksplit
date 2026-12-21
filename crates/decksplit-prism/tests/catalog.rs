mod common;

use std::fs;
use std::os::unix::fs::symlink;

use common::{PNG_MAGIC, TempDir, instance, prism_root, write};
use decksplit_prism::{CatalogAvailability, CatalogScanError, scan_catalog};

#[test]
fn discovers_base_packs_in_stable_order_and_ignores_generated_ids() {
    let temp = prism_root("catalog");
    let root = temp.path();
    instance(
        root,
        "fabulously-optimized-main",
        "Fabulously Optimized",
        "26.4.1",
        "net.fabricmc.fabric-loader",
    );
    instance(
        root,
        "fabulously-optimized-copy",
        "Fabulously Optimized",
        "26.1",
        "net.fabricmc.fabric-loader",
    );
    instance(
        root,
        "tekkit-main",
        "Tekkit",
        "1.21.1",
        "net.neoforged.neoforge",
    );
    instance(
        root,
        "renamed-folder-id",
        "Renamed Base Display Name",
        "1.20.1",
        "net.minecraftforge",
    );
    instance(
        root,
        "decksplit-generated",
        "Generated Player",
        "26.4.1",
        "net.fabricmc.fabric-loader",
    );
    instance(
        root,
        "legacy-registered-id",
        "Legacy Registered Player",
        "26.4.1",
        "net.fabricmc.fabric-loader",
    );
    let legacy =
        br#"{"schema":4,"packs":{"base":{"players":{"Kalle":{"id":"legacy-registered-id"}}}}}"#;
    write(&root.join("decksplit-v4.json"), legacy);

    let scan = scan_catalog(root).expect("catalog scan");
    assert_eq!(scan.availability, CatalogAvailability::Ready);
    let ids: Vec<&str> = scan.packs.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(
        ids,
        vec![
            "fabulously-optimized-copy",
            "fabulously-optimized-main",
            "renamed-folder-id",
            "tekkit-main"
        ]
    );
    assert_eq!(scan.generated_skipped, 2);
    assert_eq!(scan.invalid_skipped, 0);
    assert!(
        scan.issues.is_empty(),
        "unexpected issues: {:?}",
        scan.issues
    );

    let main_pack = scan
        .packs
        .iter()
        .find(|p| p.id == "fabulously-optimized-main")
        .unwrap();
    assert_eq!(main_pack.name, "Fabulously Optimized");
    assert_eq!(main_pack.minecraft, "Minecraft 26.4.1");
    assert_eq!(main_pack.loader, "Fabric 1.2.3");
    assert_eq!(main_pack.controlify, None, "Controlify must not be guessed");

    let renamed = scan
        .packs
        .iter()
        .find(|p| p.id == "renamed-folder-id")
        .unwrap();
    assert_eq!(renamed.name, "Renamed Base Display Name");
    assert_eq!(renamed.loader, "Forge 1.2.3");

    // Duplicate display names stay distinct by stable ID.
    let duplicates = scan
        .packs
        .iter()
        .filter(|p| p.name == "Fabulously Optimized")
        .count();
    assert_eq!(duplicates, 2);
    assert_eq!(fs::read(root.join("decksplit-v4.json")).unwrap(), legacy);
}

#[test]
fn returns_explicit_missing_states_and_rejects_unsafe_managed_paths() {
    let temp = TempDir::new("missing");
    let scan = scan_catalog(&temp.path().join("absent")).unwrap();
    assert_eq!(scan.availability, CatalogAvailability::MissingRoot);
    assert!(scan.packs.is_empty());

    let scan = scan_catalog(temp.path()).unwrap();
    assert_eq!(scan.availability, CatalogAvailability::MissingPrism);

    fs::create_dir_all(temp.path().join("PrismLauncher")).unwrap();
    let scan = scan_catalog(temp.path()).unwrap();
    assert_eq!(scan.availability, CatalogAvailability::MissingInstances);

    let other = TempDir::new("symlink");
    let real = other.path().join("real");
    fs::create_dir_all(&real).unwrap();
    symlink(&real, other.path().join("PrismLauncher")).unwrap();
    let err = scan_catalog(other.path()).unwrap_err();
    assert!(matches!(err, CatalogScanError::UnsafePath { .. }));

    let instances = prism_root("instances-symlink");
    let real_instances = instances.path().join("real-instances");
    fs::rename(
        instances.path().join("PrismLauncher/instances"),
        &real_instances,
    )
    .unwrap();
    symlink(
        &real_instances,
        instances.path().join("PrismLauncher/instances"),
    )
    .unwrap();
    let err = scan_catalog(instances.path()).unwrap_err();
    assert!(matches!(err, CatalogScanError::UnsafePath { .. }));
}

#[test]
fn skips_invalid_instances_and_reports_actionable_issues() {
    let temp = prism_root("invalid");
    let root = temp.path();
    instance(
        root,
        "good",
        "Good Pack",
        "1.21.1",
        "net.fabricmc.fabric-loader",
    );

    let dir = root.join("PrismLauncher/instances");
    // Hidden/temp directories created by Prism (for example `.tmp`) are ignored silently.
    fs::create_dir_all(dir.join(".tmp")).unwrap();
    fs::create_dir_all(dir.join(".hidden-temp")).unwrap();
    // Missing instance.cfg.
    fs::create_dir_all(dir.join("missing-cfg")).unwrap();
    // Invalid mmc-pack JSON.
    write(&dir.join("bad-json/instance.cfg"), b"name=Bad JSON\n");
    write(&dir.join("bad-json/mmc-pack.json"), b"{not json");
    // Non-object mmc-pack.
    write(&dir.join("bad-shape/instance.cfg"), b"name=Bad Shape\n");
    write(&dir.join("bad-shape/mmc-pack.json"), b"[]");
    // Missing components: still usable with warnings and unknown metadata.
    write(
        &dir.join("no-components/instance.cfg"),
        b"name=No Components\n",
    );
    write(&dir.join("no-components/mmc-pack.json"), b"{}");
    // Missing Minecraft version / unknown loader.
    write(
        &dir.join("unknown-pack/instance.cfg"),
        b"name=Unknown Pack\n",
    );
    write(
        &dir.join("unknown-pack/mmc-pack.json"),
        br#"{"components":[{"uid":"org.example.loader","version":"1"}]}"#,
    );
    // Symlinked instance directory.
    let outside = TempDir::new("outside");
    instance(
        outside.path(),
        "linked",
        "Linked Pack",
        "1.21",
        "net.fabricmc.fabric-loader",
    );
    symlink(
        outside.path().join("PrismLauncher/instances/linked"),
        dir.join("linked"),
    )
    .unwrap();
    // Symlinked config file.
    let cfg_target = root.join("outside.cfg");
    write(&cfg_target, b"name=Symlink Config\n");
    fs::create_dir_all(dir.join("symlink-cfg")).unwrap();
    symlink(&cfg_target, dir.join("symlink-cfg/instance.cfg")).unwrap();
    write(&dir.join("symlink-cfg/mmc-pack.json"), b"{}");
    // Plain file is ignored without consuming an instance error.
    write(&dir.join("README.txt"), b"not an instance");

    let scan = scan_catalog(root).unwrap();
    let ids: Vec<&str> = scan.packs.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, vec!["good", "no-components", "unknown-pack"]);
    assert_eq!(scan.invalid_skipped, 5);
    assert!(
        scan.issues
            .iter()
            .any(|i| i.diagnostic().contains("missing instance.cfg"))
    );
    assert!(
        !scan.issues.iter().any(|i| i
            .instance_id
            .as_deref()
            .is_some_and(|id| id.starts_with('.'))),
        "hidden/temp instance directories must be ignored without issues"
    );
    assert!(
        scan.issues
            .iter()
            .any(|i| i.diagnostic().contains("invalid mmc-pack.json"))
    );
    assert!(
        scan.issues
            .iter()
            .any(|i| i.diagnostic().contains("symlink"))
    );

    let no_components = scan.packs.iter().find(|p| p.id == "no-components").unwrap();
    assert_eq!(no_components.minecraft, "Minecraft version unknown");
    assert_eq!(no_components.loader, "Unknown loader");
    assert_eq!(no_components.controlify, None);

    let unknown = scan.packs.iter().find(|p| p.id == "unknown-pack").unwrap();
    assert_eq!(unknown.minecraft, "Minecraft version unknown");
    assert_eq!(unknown.loader, "Unknown loader");
    assert!(
        scan.issues
            .iter()
            .any(|i| i.instance_id.as_deref() == Some("unknown-pack")
                && i.message.contains("missing net.minecraft"))
    );
}

#[test]
fn loads_safe_icons_and_rejects_unsafe_or_invalid_icons() {
    let temp = prism_root("icons");
    let root = temp.path();
    let icon = root.join("PrismLauncher/icons/good-icon.png");
    write(&icon, PNG_MAGIC);
    let webp_icon = root.join("PrismLauncher/icons/webp-icon.webp");
    write(&webp_icon, b"RIFF\x1a\x00\x00\x00WEBPVP8 fake");

    let dir = root.join("PrismLauncher/instances");
    write(
        &dir.join("with-icon/instance.cfg"),
        b"name=With Icon\niconKey=good-icon\n",
    );
    write(
        &dir.join("with-icon/mmc-pack.json"),
        br#"{"components":[{"uid":"net.minecraft","cachedVersion":"1.21.4"},{"uid":"net.fabricmc.fabric-loader","version":"0.16"}]}"#,
    );
    write(
        &dir.join("with-webp/instance.cfg"),
        b"name=With WebP\niconKey=webp-icon\n",
    );
    write(
        &dir.join("with-webp/mmc-pack.json"),
        br#"{"components":[{"uid":"net.minecraft","version":"1.21.4"}]}"#,
    );
    write(
        &dir.join("traversal/instance.cfg"),
        b"name=Traversal\niconKey=../secret\n",
    );
    write(
        &dir.join("traversal/mmc-pack.json"),
        br#"{"components":[{"uid":"net.minecraft","version":"1.21"}]}"#,
    );
    write(&dir.join("huge/instance.cfg"), b"name=Huge\niconKey=huge\n");
    write(
        &dir.join("huge/mmc-pack.json"),
        br#"{"components":[{"uid":"net.minecraft","version":"1.21"}]}"#,
    );
    write(
        &root.join("PrismLauncher/icons/huge.png"),
        &vec![0u8; 1024 * 1024 + 1],
    );
    write(
        &dir.join("bad-magic/instance.cfg"),
        b"name=Bad Magic\nicon=bad\n",
    );
    write(
        &dir.join("bad-magic/mmc-pack.json"),
        br#"{"components":[{"uid":"net.minecraft","version":"1.21"}]}"#,
    );
    write(&root.join("PrismLauncher/icons/bad.png"), b"not an image");
    write(
        &dir.join("linked-icon/instance.cfg"),
        b"name=Linked Icon\niconKey=linked\n",
    );
    write(
        &dir.join("linked-icon/mmc-pack.json"),
        br#"{"components":[{"uid":"net.minecraft","version":"1.21"}]}"#,
    );
    let target = TempDir::new("icon-target");
    write(&target.path().join("target.png"), PNG_MAGIC);
    symlink(
        target.path().join("target.png"),
        root.join("PrismLauncher/icons/linked.png"),
    )
    .unwrap();

    let scan = scan_catalog(root).unwrap();
    let with_icon = scan.packs.iter().find(|p| p.id == "with-icon").unwrap();
    let loaded = with_icon.icon.as_ref().expect("safe icon loaded");
    assert_eq!(loaded.key, "good-icon");
    assert_eq!(loaded.bytes, PNG_MAGIC);
    assert_eq!(with_icon.minecraft, "Minecraft 1.21.4");
    assert_eq!(with_icon.loader, "Fabric 0.16");
    let with_webp = scan.packs.iter().find(|p| p.id == "with-webp").unwrap();
    let webp = with_webp.icon.as_ref().expect("WebP icon loaded");
    assert_eq!(webp.key, "webp-icon");
    assert!(webp.bytes.starts_with(b"RIFF"));

    for id in ["traversal", "huge", "bad-magic", "linked-icon"] {
        let pack = scan.packs.iter().find(|p| p.id == id).unwrap();
        assert!(pack.icon.is_none(), "{id} should not load an icon");
        assert!(
            scan.issues
                .iter()
                .any(|i| i.instance_id.as_deref() == Some(id) && i.message.contains("icon")),
            "missing icon issue for {id}"
        );
    }
}

#[test]
fn malformed_legacy_state_is_nonfatal_and_never_modified() {
    let temp = prism_root("legacy");
    let root = temp.path();
    instance(root, "pack", "Pack", "1.21", "net.fabricmc.fabric-loader");
    let malformed = b"{broken legacy";
    write(&root.join("decksplit-v4.json"), malformed);
    let scan = scan_catalog(root).unwrap();
    assert_eq!(scan.packs.len(), 1);
    assert_eq!(scan.packs[0].id, "pack");
    assert!(
        scan.issues
            .iter()
            .any(|i| i.message.contains("Legacy v4 state"))
    );
    assert_eq!(fs::read(root.join("decksplit-v4.json")).unwrap(), malformed);

    let target = TempDir::new("legacy-target");
    write(&target.path().join("target.json"), b"{}");
    let other = prism_root("legacy-symlink");
    instance(
        other.path(),
        "pack",
        "Pack",
        "1.21",
        "net.fabricmc.fabric-loader",
    );
    symlink(
        target.path().join("target.json"),
        other.path().join("decksplit-v4.json"),
    )
    .unwrap();
    let scan = scan_catalog(other.path()).unwrap();
    assert_eq!(scan.packs.len(), 1);
    assert!(scan.issues.iter().any(|i| i.message.contains("symlink")));
    assert_eq!(fs::read(target.path().join("target.json")).unwrap(), b"{}");
}

#[test]
fn detects_portable_executable_and_rejects_ambiguity() {
    use std::os::unix::fs::PermissionsExt;
    let temp = prism_root("exe");
    let root = temp.path();
    assert_eq!(
        decksplit_prism::detect_prism_executable(root).unwrap(),
        None
    );

    let exe = root.join("PrismLauncher/PrismLauncher");
    write(&exe, b"#!/bin/sh\nexit 0\n");
    fs::set_permissions(&exe, fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(
        decksplit_prism::detect_prism_executable(root).unwrap(),
        None
    );
    fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(
        decksplit_prism::detect_prism_executable(root).unwrap(),
        Some("PrismLauncher".into())
    );

    let alt = root.join("PrismLauncher/prismlauncher");
    write(&alt, b"#!/bin/sh\nexit 0\n");
    fs::set_permissions(&alt, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(decksplit_prism::detect_prism_executable(root).is_err());

    let symlink_root = TempDir::new("exe-link");
    fs::create_dir_all(symlink_root.path().join("PrismLauncher")).unwrap();
    symlink(
        &exe,
        symlink_root.path().join("PrismLauncher/PrismLauncher"),
    )
    .unwrap();
    assert_eq!(
        decksplit_prism::detect_prism_executable(symlink_root.path()).unwrap(),
        None
    );
}

#[test]
fn launches_detected_executable_as_detached_child() {
    use std::os::unix::fs::PermissionsExt;
    use std::time::{Duration, Instant};

    let temp = prism_root("launch");
    let root = temp.path();
    let marker = root.join("launched.txt");
    let exe = root.join("PrismLauncher/PrismLauncher");
    write(
        &exe,
        format!(
            "#!/bin/sh\nprintf started > '{}'\nexit 0\n",
            marker.display()
        )
        .as_bytes(),
    );
    fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();
    let name = decksplit_prism::launch_prism(root).expect("launch fixture executable");
    assert_eq!(name, "PrismLauncher");
    let deadline = Instant::now() + Duration::from_secs(5);
    while !marker.exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(fs::read_to_string(&marker).unwrap(), "started");

    let missing = TempDir::new("launch-missing");
    assert!(decksplit_prism::launch_prism(missing.path()).is_err());
}
