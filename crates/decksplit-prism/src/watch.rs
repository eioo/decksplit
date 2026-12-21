//! Metadata-only filesystem fingerprint for automatic catalog rescans.
//!
//! Polling this signature is cheap and never reads file contents. It covers every location the
//! read-only scanner consults: managed root/Prism/instances folders, instance metadata, icons,
//! Prism executable candidates, enabled mod JAR metadata for Controlify detection and legacy v4
//! exclusion state. Hidden Prism temp folders inside `instances/` are ignored.

use std::ffi::OsString;
use std::fs;
use std::path::Path;
use std::time::UNIX_EPOCH;

use crate::root::default_prism_dir;

const PRISM_EXECUTABLES: [&str; 2] = ["PrismLauncher", "prismlauncher"];

struct Hasher(u64);

impl Hasher {
    fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    fn bytes(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 ^= byte as u64;
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }

    fn u64(&mut self, value: u64) {
        self.bytes(&value.to_le_bytes());
    }

    fn tag(&mut self, tag: u8) {
        self.bytes(&[tag]);
    }

    fn label(&mut self, label: &str) {
        self.tag(0xa1);
        self.u64(label.len() as u64);
        self.bytes(label.as_bytes());
    }

    fn name(&mut self, name: &OsString) {
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt;
            let bytes = name.as_os_str().as_bytes();
            self.u64(bytes.len() as u64);
            self.bytes(bytes);
        }
        #[cfg(not(unix))]
        {
            let text = name.to_string_lossy();
            self.u64(text.len() as u64);
            self.bytes(text.as_bytes());
        }
    }
}

fn hash_entry(hasher: &mut Hasher, path: &Path) {
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            let file_type = meta.file_type();
            let kind = if file_type.is_symlink() {
                1
            } else if file_type.is_dir() {
                2
            } else if file_type.is_file() {
                3
            } else {
                4
            };
            hasher.tag(0xb1);
            hasher.u64(kind);
            if !file_type.is_dir() {
                hasher.u64(meta.len());
                if let Ok(modified) = meta.modified() {
                    match modified.duration_since(UNIX_EPOCH) {
                        Ok(duration) => {
                            hasher.u64(duration.as_secs());
                            hasher.u64(duration.subsec_nanos() as u64);
                        }
                        Err(_) => hasher.tag(0xb2),
                    }
                }
                #[cfg(unix)]
                {
                    use std::os::unix::fs::MetadataExt;
                    hasher.u64(meta.dev());
                    hasher.u64(meta.ino());
                    hasher.u64(meta.ctime() as u64);
                    hasher.u64(meta.ctime_nsec() as u64);
                }
            }
            if file_type.is_symlink()
                && let Ok(target) = fs::read_link(path)
            {
                hasher.name(&target.into_os_string());
            }
        }
        Err(error) => {
            hasher.tag(0xb0);
            let kind = match error.kind() {
                std::io::ErrorKind::NotFound => 1,
                std::io::ErrorKind::PermissionDenied => 2,
                _ => 3,
            };
            hasher.u64(kind);
        }
    }
}

fn hash_children(hasher: &mut Hasher, dir: &Path, skip_hidden: bool) {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => {
            hasher.tag(0xc1);
            let kind = match error.kind() {
                std::io::ErrorKind::NotFound => 1,
                std::io::ErrorKind::PermissionDenied => 2,
                _ => 3,
            };
            hasher.u64(kind);
            return;
        }
    };
    let mut children: Vec<(OsString, fs::DirEntry)> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name();
            if skip_hidden && name.to_string_lossy().starts_with('.') {
                return None;
            }
            Some((name, entry))
        })
        .collect();
    children.sort_by(|a, b| a.0.cmp(&b.0));
    hasher.tag(0xc2);
    hasher.u64(children.len() as u64);
    for (name, entry) in children {
        hasher.name(&name);
        hash_entry(hasher, &entry.path());
    }
}

fn hash_instance(hasher: &mut Hasher, instance: &Path) {
    hash_entry(hasher, &instance.join("instance.cfg"));
    hash_entry(hasher, &instance.join("mmc-pack.json"));
    let minecraft = instance.join("minecraft");
    let mods = minecraft.join("mods");
    hasher.label("mods");
    hash_entry(hasher, &mods);
    hash_children(hasher, &mods, true);
}

/// Hash metadata for all scanner inputs under `root`. Missing paths are part of the signature so
/// creating a previously absent root, Prism folder, instance or file changes the result.
pub fn catalog_watch_signature(root: &Path) -> u64 {
    let mut hasher = Hasher::new();
    hasher.label("root");
    hash_entry(&mut hasher, root);
    hasher.label("legacy");
    hash_entry(&mut hasher, &root.join("decksplit-v4.json"));

    let prism_dir = default_prism_dir(root);
    hasher.label("prism");
    hash_entry(&mut hasher, &prism_dir);
    hasher.label("prism-executable");
    for name in PRISM_EXECUTABLES {
        hasher.name(&OsString::from(name));
        hash_entry(&mut hasher, &prism_dir.join(name));
    }
    let icons_dir = prism_dir.join("icons");
    hasher.label("icons");
    hash_entry(&mut hasher, &icons_dir);
    hash_children(&mut hasher, &icons_dir, true);

    let instances_dir = prism_dir.join("instances");
    hasher.label("instances");
    hash_entry(&mut hasher, &instances_dir);
    let Ok(entries) = fs::read_dir(&instances_dir) else {
        return hasher.0;
    };
    let mut instances: Vec<(OsString, fs::DirEntry)> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name();
            if name.to_string_lossy().starts_with('.') {
                return None;
            }
            Some((name, entry))
        })
        .collect();
    instances.sort_by(|a, b| a.0.cmp(&b.0));
    hasher.tag(0xd1);
    hasher.u64(instances.len() as u64);
    for (name, entry) in instances {
        hasher.name(&name);
        let path = entry.path();
        hash_entry(&mut hasher, &path);
        let is_dir = fs::symlink_metadata(&path)
            .map(|meta| meta.is_dir() && !meta.file_type().is_symlink())
            .unwrap_or(false);
        if is_dir {
            hash_instance(&mut hasher, &path);
        }
    }
    hasher.0
}
