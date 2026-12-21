mod common;

use std::fs;
use std::os::unix::fs::symlink;

use common::{TempDir, instance, prism_root, write};
use decksplit_prism::scan_catalog;

fn pack_started(root: &std::path::Path, id: &str) -> bool {
    let scan = scan_catalog(root).expect("scan catalog");
    scan.packs
        .iter()
        .find(|pack| pack.id == id)
        .expect("pack listed")
        .started
}

#[test]
fn launch_marker_and_logs_identify_started_instances_but_options_alone_do_not() {
    let temp = prism_root("started");
    let root = temp.path();
    instance(
        root,
        "marked",
        "Marked",
        "1.21",
        "net.fabricmc.fabric-loader",
    );
    write(
        &root.join("PrismLauncher/instances/marked/instance.cfg"),
        b"name=Marked\nlastLaunchTime=1797865994817\n",
    );
    instance(
        root,
        "logged",
        "Logged",
        "1.21",
        "net.fabricmc.fabric-loader",
    );
    write(
        &root.join("PrismLauncher/instances/logged/minecraft/logs/latest.log"),
        b"[main/INFO]: started\n",
    );
    instance(
        root,
        "overrides-only",
        "Overrides",
        "1.21",
        "net.fabricmc.fabric-loader",
    );
    write(
        &root.join("PrismLauncher/instances/overrides-only/minecraft/options.txt"),
        b"fullscreen:true\n",
    );
    instance(root, "fresh", "Fresh", "1.21", "net.fabricmc.fabric-loader");
    assert!(pack_started(root, "marked"));
    assert!(pack_started(root, "logged"));
    assert!(!pack_started(root, "overrides-only"));
    assert!(!pack_started(root, "fresh"));
}

#[test]
fn symlinked_logs_are_not_followed_as_start_evidence() {
    let temp = prism_root("started-links");
    let root = temp.path();
    instance(
        root,
        "linked",
        "Linked",
        "1.21",
        "net.fabricmc.fabric-loader",
    );
    let outside = TempDir::new("started-outside");
    write(&outside.path().join("latest.log"), b"outside log\n");
    let logs = root.join("PrismLauncher/instances/linked/minecraft/logs");
    fs::create_dir_all(&logs).unwrap();
    symlink(
        outside.path().join("latest.log"),
        root.join("PrismLauncher/instances/linked/minecraft/logs/latest.log"),
    )
    .unwrap();
    assert!(!pack_started(root, "linked"));
    assert!(
        fs::read(outside.path().join("latest.log"))
            .unwrap()
            .starts_with(b"outside")
    );
}
