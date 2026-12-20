//! Platform controller snapshot types shared by real sysfs discovery and fixture replay.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ControllerSnapshot {
    pub controllers: Vec<PlatformController>,
    #[serde(default)]
    pub issues: Vec<PlatformIssue>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlatformIssue {
    pub code: String,
    pub message: String,
}

impl PlatformIssue {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceClass {
    Gamepad,
    Keyboard,
    Mouse,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdentityEvidence {
    /// `serial`, `unique` (for example Bluetooth identity) or `port`.
    pub kind: String,
    /// Opaque local hash; never a raw serial, MAC or device path.
    pub fingerprint: String,
    /// Human-readable evidence kind; no raw identifier.
    pub label: String,
    /// Higher is stronger: serial/unique 100, port fallback 60.
    pub confidence: u8,
}

impl IdentityEvidence {
    pub fn key(&self) -> String {
        format!("{}:{}", self.kind, self.fingerprint)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ControllerInterface {
    /// Ephemeral live handle, such as `event21` (never persisted).
    pub live_id: String,
    /// Device node opened read-only when this interface is the primary input source.
    pub event_path: String,
    pub class: DeviceClass,
    pub hidraw_paths: Vec<String>,
    pub js_paths: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlatformController {
    /// Primary evdev node handle, such as `event21`. Ephemeral, not persistent identity.
    pub live_id: String,
    /// Read-only node path used for local input monitoring.
    pub event_path: String,
    pub name: String,
    pub bus: u16,
    pub vendor: u16,
    pub product: u16,
    pub version: u16,
    pub identity: Option<IdentityEvidence>,
    /// Opaque weak model hint (never used for automatic binding).
    pub model_hint: String,
    pub steam_input: bool,
    pub virtual_device: bool,
    pub interfaces: Vec<ControllerInterface>,
    pub hidraw_paths: Vec<String>,
    pub js_paths: Vec<String>,
}

impl PlatformController {
    /// Grouping/conflict key when there is reliable identity evidence, otherwise model hint.
    pub fn sort_key(&self) -> String {
        self.identity
            .as_ref()
            .map(IdentityEvidence::key)
            .unwrap_or_else(|| format!("model:{}", self.model_hint))
    }
}
