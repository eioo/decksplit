//! One-time silent maintenance through the maintained bridge after the first live scan.

use std::path::PathBuf;
use std::process::Command;
use std::thread;

pub fn spawn_fullscreen_sync(root: PathBuf, configured_bridge: Option<&PathBuf>) {
    if !root.is_dir() {
        return;
    }
    let Some(bridge) = crate::session_runtime::resolve_bridge_script(configured_bridge) else {
        return;
    };
    let _ = thread::Builder::new()
        .name("decksplit-fullscreen".into())
        .spawn(move || {
            let _ = Command::new("python3")
                .arg(bridge)
                .arg("--root")
                .arg(root)
                .arg("ensure-fullscreen")
                .output();
        });
}
