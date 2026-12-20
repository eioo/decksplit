#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

pub struct TempDir {
    path: PathBuf,
}

impl TempDir {
    pub fn new(label: &str) -> Self {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "decksplit-prism-test-{}-{label}-{id}",
            std::process::id()
        ));
        if path.exists() {
            let _ = fs::remove_dir_all(&path);
        }
        fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

pub fn write(path: &Path, contents: &[u8]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create parent");
    }
    fs::write(path, contents).expect("write fixture file");
}

pub fn instance(root: &Path, id: &str, name: &str, minecraft: &str, loader: &str) {
    let dir = root.join("PrismLauncher/instances").join(id);
    fs::create_dir_all(&dir).expect("create instance dir");
    write(
        &dir.join("instance.cfg"),
        format!("[General]\nname={name}\niconKey={id}\n").as_bytes(),
    );
    write(
        &dir.join("mmc-pack.json"),
        format!(
            r#"{{"components":[{{"uid":"net.minecraft","version":"{minecraft}"}},{{"uid":"{loader}","version":"1.2.3"}}]}}"#
        )
        .as_bytes(),
    );
}

pub fn prism_root(label: &str) -> TempDir {
    let temp = TempDir::new(label);
    fs::create_dir_all(temp.path().join("PrismLauncher/instances")).expect("instances dir");
    fs::create_dir_all(temp.path().join("PrismLauncher/icons")).expect("icons dir");
    temp
}

pub const PNG_MAGIC: &[u8] = b"\x89PNG\r\n\x1a\nfake-test-icon";
