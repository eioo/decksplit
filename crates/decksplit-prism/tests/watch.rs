mod common;

use std::fs;

use common::{TempDir, instance, prism_root, write};
use decksplit_prism::catalog_watch_signature;

#[test]
fn signature_tracks_catalog_inputs_and_ignores_hidden_temp_folders() {
    let temp = TempDir::new("watch");
    let root = temp.path().join("missing-root");
    let missing = catalog_watch_signature(&root);

    fs::create_dir_all(root.join("PrismLauncher/instances")).unwrap();
    let created_root = catalog_watch_signature(&root);
    assert_ne!(missing, created_root);

    instance(
        &root,
        "alpha-main",
        "Alpha",
        "1.21.1",
        "net.fabricmc.fabric-loader",
    );
    let created_instance = catalog_watch_signature(&root);
    assert_ne!(created_root, created_instance);

    write(
        &root.join("PrismLauncher/instances/alpha-main/instance.cfg"),
        b"[General]\nname=Alpha Renamed\n",
    );
    let renamed = catalog_watch_signature(&root);
    assert_ne!(created_instance, renamed);

    fs::create_dir_all(root.join("PrismLauncher/instances/.tmp")).unwrap();
    assert_eq!(renamed, catalog_watch_signature(&root));

    let mods = root.join("PrismLauncher/instances/alpha-main/minecraft/mods");
    fs::create_dir_all(&mods).unwrap();
    let mods_created = catalog_watch_signature(&root);
    assert_ne!(renamed, mods_created);
    fs::write(mods.join("controlify.jar"), b"jar").unwrap();
    let jar_added = catalog_watch_signature(&root);
    assert_ne!(mods_created, jar_added);

    write(&root.join("decksplit-v4.json"), b"{\"schema\":4}");
    assert_ne!(jar_added, catalog_watch_signature(&root));

    fs::create_dir_all(root.join("PrismLauncher/icons")).unwrap();
    fs::write(root.join("PrismLauncher/icons/alpha.png"), b"icon").unwrap();
    let icon_added = catalog_watch_signature(&root);

    fs::remove_dir_all(root.join("PrismLauncher/instances/alpha-main")).unwrap();
    let removed = catalog_watch_signature(&root);
    assert_ne!(icon_added, removed);
    let stable = prism_root("watch-stable");
    assert_eq!(
        catalog_watch_signature(stable.path()),
        catalog_watch_signature(stable.path())
    );
}
