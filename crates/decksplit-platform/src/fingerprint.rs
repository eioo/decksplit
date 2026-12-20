//! Grouping raw input interfaces into physical controllers and hashing identity evidence.

use crate::model::{
    ControllerInterface, ControllerSnapshot, DeviceClass, IdentityEvidence, PlatformController,
    PlatformIssue,
};
use crate::sha256::{HASH_DOMAIN, sha256_hex};

/// One evdev interface discovered from sysfs or supplied by a labeled replay fixture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawDevice {
    pub node: String,
    pub event_path: String,
    pub parent: String,
    pub name: String,
    pub bus: u16,
    pub vendor: u16,
    pub product: u16,
    pub version: u16,
    pub uniq: String,
    pub phys: String,
    pub class: DeviceClass,
    pub hidraw_paths: Vec<String>,
    pub js_paths: Vec<String>,
    pub virtual_override: Option<bool>,
    pub steam_input_override: Option<bool>,
}

fn normalized(value: &str) -> Option<&str> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.chars().all(|c| c == '0' || c == ':') {
        None
    } else {
        Some(trimmed)
    }
}

fn looks_like_mac(value: &str) -> bool {
    let parts: Vec<&str> = value.split(':').collect();
    parts.len() == 6
        && parts
            .iter()
            .all(|part| part.len() == 2 && part.chars().all(|c| c.is_ascii_hexdigit()))
}

fn model_hint_value(raw: &RawDevice) -> String {
    let material = format!(
        "{HASH_DOMAIN}\0model\0{:04x}\0{:04x}\0{:04x}\0{:04x}\0{}",
        raw.bus,
        raw.vendor,
        raw.product,
        raw.version,
        raw.name.trim()
    );
    sha256_hex(material.as_bytes())
}

fn identity_for(raw: &RawDevice) -> Option<IdentityEvidence> {
    if let Some(unique) = normalized(&raw.uniq) {
        let (kind, label) = if looks_like_mac(unique) {
            ("unique", "Bluetooth identity")
        } else {
            ("serial", "Unique serial")
        };
        let material = format!(
            "{HASH_DOMAIN}\0{kind}\0{:04x}\0{:04x}\0{:04x}\0{unique}",
            raw.bus, raw.vendor, raw.product
        );
        return Some(IdentityEvidence {
            kind: kind.into(),
            fingerprint: sha256_hex(material.as_bytes()),
            label: label.into(),
            confidence: 100,
        });
    }
    if let Some(phys) = normalized(&raw.phys) {
        let material = format!(
            "{HASH_DOMAIN}\0port\0{:04x}\0{:04x}\0{:04x}\0{:04x}\0{}\0{phys}",
            raw.bus,
            raw.vendor,
            raw.product,
            raw.version,
            raw.name.trim()
        );
        return Some(IdentityEvidence {
            kind: "port".into(),
            fingerprint: sha256_hex(material.as_bytes()),
            label: "USB port + model".into(),
            confidence: 60,
        });
    }
    None
}

fn friendly_name(raw: &RawDevice) -> String {
    let name = raw.name.trim();
    if !name.is_empty() {
        return name.to_string();
    }
    match (raw.vendor, raw.product) {
        (0x28de, 0x1205) => "Steam Deck Controller".into(),
        _ => format!("Controller {:04x}:{:04x}", raw.vendor, raw.product),
    }
}

/// Group aliases/interfaces sharing one physical parent, select a gamepad primary node and
/// compute opaque evidence. Sorting is deterministic by primary live ID.
pub fn group_devices(raw: &[RawDevice]) -> ControllerSnapshot {
    use std::collections::BTreeMap;

    let mut groups: BTreeMap<String, Vec<RawDevice>> = BTreeMap::new();
    for device in raw {
        groups
            .entry(device.parent.clone())
            .or_default()
            .push(device.clone());
    }

    let mut controllers = Vec::new();
    let mut issues = Vec::new();
    for (parent, mut interfaces) in groups {
        // Prefer a gamepad interface (evdev BTN_SOUTH), then keyboard/mouse, deterministic node.
        let class_rank = |class: DeviceClass| match class {
            DeviceClass::Gamepad => 0,
            DeviceClass::Keyboard => 1,
            DeviceClass::Mouse => 2,
            DeviceClass::Other => 3,
        };
        interfaces.sort_by(|a, b| {
            class_rank(a.class)
                .cmp(&class_rank(b.class))
                .then_with(|| a.node.cmp(&b.node))
        });
        let primary = interfaces
            .iter()
            .find(|i| i.class == DeviceClass::Gamepad)
            .or_else(|| interfaces.iter().find(|i| i.class != DeviceClass::Other));
        let Some(primary) = primary else {
            issues.push(PlatformIssue::new(
                "ignored-interface",
                format!("Ignored non-gamepad input group at {parent}"),
            ));
            continue;
        };
        if primary.class != DeviceClass::Gamepad {
            continue;
        }
        // Pick strongest identity across grouped interfaces (usually the gamepad itself).
        let identity = interfaces
            .iter()
            .filter_map(identity_for)
            .max_by_key(|evidence| evidence.confidence);
        let model_hint = model_hint_value(primary);
        let name = friendly_name(primary);
        let virtual_device = primary.virtual_override.unwrap_or_else(|| {
            primary.bus == 0x0006
                || name.to_ascii_lowercase().contains("virtual")
                || name.to_ascii_lowercase().contains("uinput")
        });
        let steam_input = primary.steam_input_override.unwrap_or_else(|| {
            primary.vendor == 0x28de && !name.to_ascii_lowercase().contains("steam deck")
        });
        let mut hidraw_paths = Vec::new();
        let mut js_paths = Vec::new();
        let mut interface_list = Vec::new();
        for interface in &interfaces {
            for path in &interface.hidraw_paths {
                if !hidraw_paths.contains(path) {
                    hidraw_paths.push(path.clone());
                }
            }
            for path in &interface.js_paths {
                if !js_paths.contains(path) {
                    js_paths.push(path.clone());
                }
            }
            interface_list.push(ControllerInterface {
                live_id: interface.node.clone(),
                event_path: interface.event_path.clone(),
                class: interface.class,
                hidraw_paths: interface.hidraw_paths.clone(),
                js_paths: interface.js_paths.clone(),
            });
        }
        controllers.push(PlatformController {
            live_id: primary.node.clone(),
            event_path: primary.event_path.clone(),
            name,
            bus: primary.bus,
            vendor: primary.vendor,
            product: primary.product,
            version: primary.version,
            identity,
            model_hint,
            steam_input,
            virtual_device,
            interfaces: interface_list,
            hidraw_paths,
            js_paths,
        });
    }
    controllers.sort_by(|a, b| {
        a.sort_key()
            .cmp(&b.sort_key())
            .then_with(|| a.live_id.cmp(&b.live_id))
    });
    ControllerSnapshot {
        controllers,
        issues,
    }
}

/// Compute identity and model hint for a single raw device (fixture helpers/tests).
pub fn fingerprint_controller(raw: &RawDevice) -> Option<IdentityEvidence> {
    identity_for(raw)
}

/// Weak model hint for UI diagnostics; never used for automatic binding.
pub fn model_hint(raw: &RawDevice) -> String {
    model_hint_value(raw)
}
