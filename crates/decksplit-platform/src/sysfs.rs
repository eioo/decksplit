//! Read-only sysfs input discovery with bounded, symlink-safe metadata reads.

use std::fs;
use std::path::{Path, PathBuf};

use crate::fingerprint::{RawDevice, group_devices};
use crate::model::{ControllerSnapshot, DeviceClass, PlatformIssue};

const MAX_SYSFS_METADATA: u64 = 8 * 1024;

fn under_root(root: &Path, path: &Path) -> bool {
    path.starts_with(root)
}

fn canonical_under(root: &Path, path: &Path) -> Result<PathBuf, String> {
    let canonical = fs::canonicalize(path).map_err(|e| format!("cannot resolve: {e}"))?;
    if !under_root(root, &canonical) {
        return Err("path escapes the scanned sysfs root".into());
    }
    Ok(canonical)
}

fn read_optional(root: &Path, path: &Path) -> Result<Option<String>, String> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => {
            // Intermediate sysfs directories may be symlinks; final metadata files must resolve
            // inside the scanned root and stay regular/bounded.
        }
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("metadata stat failed: {error}")),
    }
    let canonical = match canonical_under(root, path) {
        Ok(path) => path,
        Err(_) if !path.exists() => return Ok(None),
        Err(error) => return Err(error),
    };
    let meta = fs::metadata(&canonical).map_err(|e| format!("metadata stat failed: {e}"))?;
    if !meta.is_file() {
        return Err("metadata path is not a regular file".into());
    }
    if meta.len() > MAX_SYSFS_METADATA {
        return Err("metadata file exceeds size cap".into());
    }
    let raw = fs::read_to_string(&canonical).map_err(|e| format!("metadata read failed: {e}"))?;
    Ok(Some(raw.trim().to_string()))
}

fn read_u16(root: &Path, path: &Path) -> u16 {
    read_optional(root, path)
        .ok()
        .flatten()
        .and_then(|value| u16::from_str_radix(value.trim_start_matches("0x"), 16).ok())
        .unwrap_or(0)
}

/// Whether a Linux sysfs capability bitmap contains `code`. The kernel prints bitmap words in
/// reverse order: highest word first, with bits least-significant first inside each word (for
/// example an Xbox controller's gamepad buttons live in the first printed word).
pub fn bitmap_contains(bitmap: &str, code: u64) -> bool {
    let word_bits = 64u64;
    let word_index = (code / word_bits) as usize;
    let bit = code % word_bits;
    bitmap
        .split_whitespace()
        .rev()
        .nth(word_index)
        .and_then(|word| u64::from_str_radix(word, 16).ok())
        .is_some_and(|word| (word >> bit) & 1 == 1)
}

fn classify(capabilities: &str) -> DeviceClass {
    const BTN_SOUTH: u64 = 0x130;
    const BTN_LEFT: u64 = 0x110;
    const KEY_SPACE: u64 = 57;
    if bitmap_contains(capabilities, BTN_SOUTH) {
        DeviceClass::Gamepad
    } else if bitmap_contains(capabilities, BTN_LEFT) {
        DeviceClass::Mouse
    } else if bitmap_contains(capabilities, KEY_SPACE) {
        DeviceClass::Keyboard
    } else {
        DeviceClass::Other
    }
}

fn names_in(dir: &Path, prefix: &str) -> Vec<String> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter_map(|entry| entry.file_name().to_str().map(str::to_string))
        .filter(|name| name.starts_with(prefix))
        .collect();
    names.sort();
    names
}

/// Scan a sysfs-rooted input tree and group physical controller interfaces.
pub fn scan_sysfs(sys_root: &Path) -> ControllerSnapshot {
    let root = match fs::canonicalize(sys_root) {
        Ok(root) => root,
        Err(error) => {
            return ControllerSnapshot {
                controllers: Vec::new(),
                issues: vec![PlatformIssue::new(
                    "sysfs-unavailable",
                    format!("Input metadata unavailable: {error}"),
                )],
            };
        }
    };
    let class_input = root.join("class/input");
    let entries = match fs::read_dir(&class_input) {
        Ok(entries) => entries,
        Err(_) => return ControllerSnapshot::default(),
    };
    let mut raw = Vec::new();
    let mut issues = Vec::new();
    let mut event_nodes = Vec::new();
    for entry in entries.flatten() {
        let Some(name) = entry.file_name().to_str().map(str::to_string) else {
            continue;
        };
        if name.starts_with("event") && name[5..].chars().all(|c| c.is_ascii_digit()) {
            event_nodes.push(name);
        }
    }
    event_nodes.sort();

    for node in event_nodes {
        let entry_path = class_input.join(&node);
        let entry = match canonical_under(&root, &entry_path) {
            Ok(path) => path,
            Err(reason) => {
                issues.push(PlatformIssue::new(
                    "unsafe-input-node",
                    format!("Skipped {node}: {reason}"),
                ));
                continue;
            }
        };
        let device = match canonical_under(&root, &entry.join("device")) {
            Ok(path) => path,
            Err(reason) => {
                let code = if reason.contains("escapes") {
                    "unsafe-input-node"
                } else {
                    "missing-input-device"
                };
                issues.push(PlatformIssue::new(
                    code,
                    format!("Skipped {node}: {reason}"),
                ));
                continue;
            }
        };
        let parent = fs::canonicalize(device.join("device"))
            .ok()
            .filter(|path| under_root(&root, path))
            .unwrap_or_else(|| device.clone());
        let read = |file: &str| read_optional(&root, &device.join(file));
        let name = match read("name") {
            Ok(Some(name)) => name,
            Ok(None) => String::new(),
            Err(reason) => {
                issues.push(PlatformIssue::new(
                    "metadata-error",
                    format!("Skipped {node}: {reason}"),
                ));
                continue;
            }
        };
        let uniq = read("uniq").ok().flatten().unwrap_or_default();
        let phys = read("phys").ok().flatten().unwrap_or_default();
        let capabilities = match read("capabilities/key") {
            Ok(Some(caps)) => caps,
            Ok(None) => String::new(),
            Err(reason) => {
                issues.push(PlatformIssue::new(
                    "metadata-error",
                    format!("Skipped {node}: {reason}"),
                ));
                continue;
            }
        };
        let class = classify(&capabilities);
        let bus = read_u16(&root, &device.join("id/bustype"));
        let vendor = read_u16(&root, &device.join("id/vendor"));
        let product = read_u16(&root, &device.join("id/product"));
        let version = read_u16(&root, &device.join("id/version"));

        let mut hidraw_paths: Vec<String> = names_in(&parent.join("hidraw"), "hidraw")
            .into_iter()
            .map(|name| format!("/dev/{name}"))
            .collect();
        let mut js_paths: Vec<String> = names_in(&device, "js")
            .into_iter()
            .map(|name| format!("/dev/input/{name}"))
            .collect();
        if let Ok(js_entries) = fs::read_dir(&class_input) {
            for js_entry in js_entries.flatten() {
                let Some(js_name) = js_entry.file_name().to_str().map(str::to_string) else {
                    continue;
                };
                if !js_name.starts_with("js") {
                    continue;
                }
                let js_device = fs::canonicalize(js_entry.path().join("device")).ok();
                if js_device.as_deref() == Some(device.as_path()) {
                    let path = format!("/dev/input/{js_name}");
                    if !js_paths.contains(&path) {
                        js_paths.push(path);
                    }
                }
            }
        }
        hidraw_paths.sort();
        js_paths.sort();

        raw.push(RawDevice {
            node: node.clone(),
            event_path: format!("/dev/input/{node}"),
            parent: parent.display().to_string(),
            name,
            bus,
            vendor,
            product,
            version,
            uniq,
            phys,
            class,
            hidraw_paths,
            js_paths,
            virtual_override: None,
            steam_input_override: None,
        });
    }
    let mut snapshot = group_devices(&raw);
    snapshot.issues.extend(issues);
    snapshot
}

/// Scan the host's `/sys/class/input` tree read-only.
pub fn scan_host() -> ControllerSnapshot {
    scan_sysfs(Path::new("/sys"))
}

#[cfg(test)]
mod tests {
    use super::{bitmap_contains, scan_sysfs};
    use crate::model::DeviceClass;
    use std::fs;
    use std::os::unix::fs::symlink;

    fn write(path: &std::path::Path, text: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, text).unwrap();
    }

    fn add_event(root: &std::path::Path, physical: &str, event: &str, files: &[(&str, &str)]) {
        let physical_dir = root.join("devices").join(physical);
        let input_dir = physical_dir.join("input/input1");
        let event_dir = input_dir.join(event);
        fs::create_dir_all(&event_dir).unwrap();
        fs::create_dir_all(root.join("class/input")).unwrap();
        symlink("..", event_dir.join("device")).unwrap();
        symlink("../..", input_dir.join("device")).unwrap();
        for (relative, content) in files {
            write(&input_dir.join(relative), content);
        }
        symlink(&event_dir, root.join("class/input").join(event)).unwrap();
    }

    // Linux sysfs prints bitmap words highest-word first. This mirrors a real Xbox Wireless
    // Controller: BTN_SOUTH..BTN_THUMBR (0x130..0x13e) are in the first printed (word 4) slot.
    const GAMEPAD_KEYS: &str = "1000000000000 0 0 0 0";

    #[test]
    fn parses_capabilities_and_groups_hidraw_js_siblings() {
        assert!(bitmap_contains("8000 10000000000000 0", 116));
        assert!(!bitmap_contains("8000 10000000000000 0", 117));
        assert!(bitmap_contains("8000 10000000000000 0", 143)); // KEY_WAKEUP in word 2
        assert!(bitmap_contains(GAMEPAD_KEYS, 0x130));

        let xbox = "7cdb000000000000 0 0 0 0";
        assert!(bitmap_contains(xbox, 0x130)); // BTN_SOUTH
        assert!(bitmap_contains(xbox, 0x131)); // BTN_EAST
        assert!(bitmap_contains(xbox, 0x13b)); // BTN_START
        assert!(bitmap_contains(xbox, 0x13c)); // BTN_MODE
        assert!(!bitmap_contains(xbox, 0x110)); // BTN_LEFT
        assert!(!bitmap_contains(xbox, 57)); // KEY_SPACE

        let keyboard = "1000000000007 ff9f207ac14057ff febeffdfffefffff fffffffffffffffe";
        assert!(bitmap_contains(keyboard, 57)); // KEY_SPACE in last printed (word 0)
        assert!(bitmap_contains(keyboard, 30)); // KEY_A
        assert!(bitmap_contains(keyboard, 1)); // KEY_ESC
        assert!(!bitmap_contains(keyboard, 0)); // KEY_RESERVED is clear

        let temp = std::env::temp_dir().join(format!("decksplit-sysfs-{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp);
        let root = temp.join("sys");
        add_event(
            &root,
            "usb6/6-1",
            "event10",
            &[
                ("name", "Xbox Wireless Controller\n"),
                ("uniq", "xbox-serial-a1\n"),
                ("phys", "usb-6-1/input0\n"),
                ("id/bustype", "0003\n"),
                ("id/vendor", "045e\n"),
                ("id/product", "0b13\n"),
                ("id/version", "0110\n"),
                ("capabilities/key", GAMEPAD_KEYS),
            ],
        );
        write(&root.join("devices/usb6/6-1/hidraw/hidraw7"), "");
        write(&root.join("devices/usb6/6-1/input/input1/js0"), "");
        add_event(
            &root,
            "pci/0000:00:1f.3/sound/card1",
            "event20",
            &[
                ("name", "HD-Audio Generic Front Headphone\n"),
                ("capabilities/key", "0"),
            ],
        );
        let snapshot = scan_sysfs(&root);
        assert_eq!(
            snapshot.controllers.len(),
            1,
            "issues: {:?}",
            snapshot.issues
        );
        assert!(
            snapshot.issues.is_empty(),
            "ordinary non-gamepad input groups should not produce discovery issues: {:?}",
            snapshot.issues
        );
        let controller = &snapshot.controllers[0];
        assert_eq!(controller.name, "Xbox Wireless Controller");
        assert_eq!(controller.live_id, "event10");
        assert_eq!(controller.vendor, 0x045e);
        assert_eq!(controller.product, 0x0b13);
        assert_eq!(controller.identity.as_ref().unwrap().kind, "serial");
        assert_eq!(controller.hidraw_paths, vec!["/dev/hidraw7"]);
        assert_eq!(controller.js_paths, vec!["/dev/input/js0"]);
        assert!(!controller.virtual_device);
        let _ = fs::remove_dir_all(&temp);
    }

    #[test]
    fn groups_gamepad_and_pointer_interfaces_of_one_physical_device() {
        let temp =
            std::env::temp_dir().join(format!("decksplit-sysfs-group-{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp);
        let root = temp.join("sys");
        let physical = "pci/0000:01:00.0/usb6/6-1";
        let device_dir = root.join("devices").join(physical);
        let gamepad_input = device_dir.join("input/input1");
        let keyboard_input = device_dir.join("input/input2");
        fs::create_dir_all(gamepad_input.join("event10")).unwrap();
        fs::create_dir_all(keyboard_input.join("event11")).unwrap();
        fs::create_dir_all(root.join("class/input")).unwrap();
        symlink("../..", gamepad_input.join("device")).unwrap();
        symlink("../..", keyboard_input.join("device")).unwrap();
        symlink("..", gamepad_input.join("event10/device")).unwrap();
        symlink("..", keyboard_input.join("event11/device")).unwrap();
        write(&gamepad_input.join("name"), "8BitDo Ultimate\n");
        write(&gamepad_input.join("uniq"), "8bitdo-serial\n");
        write(&gamepad_input.join("capabilities/key"), GAMEPAD_KEYS);
        write(&keyboard_input.join("name"), "8BitDo Keyboard\n");
        write(&keyboard_input.join("capabilities/key"), "200000000000000");
        for (event, input) in [("event11", "input2"), ("event10", "input1")] {
            symlink(
                device_dir.join("input").join(input).join(event),
                root.join("class/input").join(event),
            )
            .unwrap();
        }
        let snapshot = scan_sysfs(&root);
        assert_eq!(snapshot.controllers.len(), 1);
        let controller = &snapshot.controllers[0];
        assert_eq!(controller.name, "8BitDo Ultimate");
        assert_eq!(controller.live_id, "event10");
        assert_eq!(controller.interfaces.len(), 2);
        assert!(
            controller
                .interfaces
                .iter()
                .any(|i| i.class == DeviceClass::Keyboard)
        );
        let _ = fs::remove_dir_all(&temp);
    }

    #[test]
    fn rejects_escaping_symlinks_and_oversized_metadata() {
        let temp =
            std::env::temp_dir().join(format!("decksplit-sysfs-unsafe-{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp);
        let root = temp.join("sys");
        let outside = temp.join("outside");
        fs::create_dir_all(root.join("class/input")).unwrap();
        write(&outside.join("name"), "Outside Controller\n");
        let bad = root.join("class/input/event1");
        fs::create_dir_all(&bad).unwrap();
        symlink(&outside, bad.join("device")).unwrap();
        let snapshot = scan_sysfs(&root);
        assert!(snapshot.controllers.is_empty());
        assert!(
            snapshot
                .issues
                .iter()
                .any(|i| i.code == "unsafe-input-node")
        );

        let huge = root.join("devices/huge/input/input1");
        fs::create_dir_all(huge.join("event2")).unwrap();
        symlink("..", huge.join("event2/device")).unwrap();
        write(&huge.join("name"), &"x".repeat(9000));
        write(&huge.join("capabilities/key"), GAMEPAD_KEYS);
        symlink(huge.join("event2"), root.join("class/input/event2")).unwrap();
        let snapshot = scan_sysfs(&root);
        assert!(
            snapshot.controllers.is_empty(),
            "oversized name must be skipped"
        );
        let _ = fs::remove_dir_all(&temp);
    }
}
