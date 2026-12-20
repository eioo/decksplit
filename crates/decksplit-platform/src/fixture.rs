//! Labeled fixture replay for controller discovery (no real device access).

use std::fs;
use std::path::Path;

use serde::Deserialize;

use crate::fingerprint::{RawDevice, group_devices};
use crate::model::{ControllerSnapshot, DeviceClass};

const MAX_FIXTURE_BYTES: u64 = 256 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FixtureFile {
    schema_version: u32,
    #[serde(default)]
    name: String,
    devices: Vec<FixtureDevice>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FixtureDevice {
    node: String,
    name: String,
    #[serde(default = "zero_hex")]
    bus: String,
    #[serde(default = "zero_hex")]
    vendor: String,
    #[serde(default = "zero_hex")]
    product: String,
    #[serde(default = "zero_hex")]
    version: String,
    #[serde(default)]
    uniq: String,
    #[serde(default)]
    phys: String,
    #[serde(default)]
    parent: Option<String>,
    #[serde(default)]
    class: Option<String>,
    #[serde(default)]
    hidraw: Vec<String>,
    #[serde(default)]
    js: Vec<String>,
    #[serde(default)]
    virtual_device: Option<bool>,
    #[serde(default)]
    steam_input: Option<bool>,
}

fn zero_hex() -> String {
    "0000".into()
}

fn parse_hex_u16(value: &str, field: &str) -> Result<u16, String> {
    let trimmed = value.trim().trim_start_matches("0x");
    if trimmed.is_empty() || trimmed.len() > 4 {
        return Err(format!("{field} must be a 16-bit hex value"));
    }
    u16::from_str_radix(trimmed, 16).map_err(|_| format!("{field} must be a 16-bit hex value"))
}

fn parse_class(raw: Option<&str>) -> Result<DeviceClass, String> {
    match raw.unwrap_or("gamepad") {
        "gamepad" => Ok(DeviceClass::Gamepad),
        "keyboard" => Ok(DeviceClass::Keyboard),
        "mouse" => Ok(DeviceClass::Mouse),
        "other" => Ok(DeviceClass::Other),
        other => Err(format!("unknown device class {other:?}")),
    }
}

/// Parse one labeled replay JSON document into a grouped controller snapshot.
pub fn parse_fixture(raw: &str) -> Result<ControllerSnapshot, String> {
    let file: FixtureFile = serde_json::from_str(raw)
        .map_err(|error| format!("invalid controller fixture: {error}"))?;
    if file.schema_version != 1 {
        return Err(format!(
            "unsupported controller fixture schema {} (expected 1)",
            file.schema_version
        ));
    }
    let _label = file.name;
    let mut devices = Vec::new();
    for device in file.devices {
        if device.node.is_empty()
            || !device
                .node
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Err(format!("unsafe controller fixture node {:?}", device.node));
        }
        let parent = device.parent.unwrap_or_else(|| device.node.clone());
        devices.push(RawDevice {
            event_path: format!("/dev/input/{}", device.node),
            node: device.node,
            parent,
            name: device.name,
            bus: parse_hex_u16(&device.bus, "bus")?,
            vendor: parse_hex_u16(&device.vendor, "vendor")?,
            product: parse_hex_u16(&device.product, "product")?,
            version: parse_hex_u16(&device.version, "version")?,
            uniq: device.uniq,
            phys: device.phys,
            class: parse_class(device.class.as_deref())?,
            hidraw_paths: device.hidraw,
            js_paths: device.js,
            virtual_override: device.virtual_device,
            steam_input_override: device.steam_input,
        });
    }
    Ok(group_devices(&devices))
}

/// Read a bounded replay JSON file and parse it.
pub fn load_fixture(path: &Path) -> Result<ControllerSnapshot, String> {
    let meta =
        fs::symlink_metadata(path).map_err(|e| format!("controller replay unreadable: {e}"))?;
    if !meta.is_file() {
        return Err("controller replay path is not a regular file".into());
    }
    if meta.len() > MAX_FIXTURE_BYTES {
        return Err("controller replay file exceeds 256 KiB".into());
    }
    let raw =
        fs::read_to_string(path).map_err(|e| format!("controller replay read failed: {e}"))?;
    parse_fixture(&raw)
}

#[cfg(test)]
mod tests {
    use super::parse_fixture;

    #[test]
    fn rejects_bad_schema_and_unsafe_nodes() {
        assert!(parse_fixture(r#"{"schema_version":2,"devices":[]}"#).is_err());
        assert!(parse_fixture(r#"{"schema_version":1,"devices":[]}"#).is_ok());
        let unsafe_node = r#"{"schema_version":1,"devices":[
            {"node":"../event1","name":"Bad"}
        ]}"#;
        assert!(parse_fixture(unsafe_node).is_err());
        let bad_vendor = r#"{"schema_version":1,"devices":[
            {"node":"event1","name":"Bad","vendor":"zzzz"}
        ]}"#;
        assert!(parse_fixture(bad_vendor).is_err());
    }
}
