//! M5 session coordinator: map explicit player identities to isolated runtime slots.
//!
//! Each slot invokes the maintained Python bridge (`backend/bridge.py`) with an explicit offline
//! alias inside that slot's Gamescope/Bubblewrap environment. The bridge performs persistent clone
//! preparation/mod sync/account selection/fullscreen/Controlify handling and holds one lock through
//! Prism and Java exit. This module is pure planning plus secure event parsing; process lifecycle
//! uses the existing owned-group `SessionSupervisor`.

use std::path::{Path, PathBuf};

use decksplit_core::geometry::{LayoutChoice, compute_layout};
use decksplit_core::{validate_alias, validate_server};
use serde_json::Value;

use crate::error::RuntimeError;
use crate::plan::{
    RuntimeConfig, RuntimeDevice, RuntimePlan, RuntimeRequest, SlotRequest, build_plan,
    find_executable,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionSlotSpec {
    pub player_id: String,
    pub display_name: String,
    pub alias: String,
    /// Index into `SessionRequest::devices`; one controller/device group per player.
    pub device_index: usize,
    pub account: Option<String>,
}

#[derive(Clone, Debug)]
pub struct SessionRequest {
    pub root: PathBuf,
    pub bridge_script: PathBuf,
    pub python: PathBuf,
    pub base_id: String,
    /// `None` uses the pack's saved v4 server; `Some("")` explicitly disables a saved server.
    pub server: Option<String>,
    pub screen_width: u32,
    pub screen_height: u32,
    pub layout: LayoutChoice,
    pub devices: Vec<RuntimeDevice>,
    pub slots: Vec<SessionSlotSpec>,
    pub config: RuntimeConfig,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionSlotIdentity {
    pub index: usize,
    pub label: String,
    pub player_id: String,
    pub display_name: String,
    pub alias: String,
    pub device_index: usize,
    pub account: Option<String>,
}

#[derive(Clone, Debug)]
pub struct SessionPlan {
    pub plan: RuntimePlan,
    pub slots: Vec<SessionSlotIdentity>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BridgeEvent {
    pub slot_index: usize,
    pub event: String,
    pub payload: Value,
}

fn validate_path_component(value: &str, label: &str) -> Result<(), RuntimeError> {
    if value.is_empty()
        || value == "."
        || value == ".."
        || value.starts_with('-')
        || value.chars().any(|c| c.is_control())
        || value.contains(['/', '\\'])
        || Path::new(value).file_name().and_then(|n| n.to_str()) != Some(value)
    {
        return Err(RuntimeError::InvalidRequest(format!(
            "{label} is not a safe instance/profile value"
        )));
    }
    Ok(())
}

fn validate_alias_arg(alias: &str) -> Result<(), RuntimeError> {
    validate_alias(alias).map_err(RuntimeError::InvalidRequest)?;
    if alias.eq_ignore_ascii_case("guest") {
        return Err(RuntimeError::InvalidRequest(
            "Guest is not a persistent player alias".into(),
        ));
    }
    Ok(())
}

/// Validate and build the isolated session plan. Pure apart from resolving existing root/bridge
/// paths and the Python executable; no process or user-data writes occur here.
pub fn build_session_plan(request: &SessionRequest) -> Result<SessionPlan, RuntimeError> {
    if !request.root.is_dir() {
        return Err(RuntimeError::InvalidRequest(format!(
            "managed root folder not found: {}",
            request.root.display()
        )));
    }
    if !request.bridge_script.is_file() {
        return Err(RuntimeError::InvalidRequest(format!(
            "bridge script not found: {}",
            request.bridge_script.display()
        )));
    }
    validate_path_component(&request.base_id, "base pack ID")?;
    if let Some(server) = &request.server {
        if server.starts_with('-') {
            return Err(RuntimeError::InvalidRequest(
                "server address must not start with '-'".into(),
            ));
        }
        if let Err(reason) = validate_server(server) {
            return Err(RuntimeError::InvalidRequest(reason));
        }
    }
    if request.slots.is_empty() || request.slots.len() > 4 {
        return Err(RuntimeError::InvalidRequest(
            "session requires 1 to 4 active slots".into(),
        ));
    }
    request
        .layout
        .support(request.slots.len())
        .map_err(|reason| RuntimeError::InvalidRequest(reason.to_string()))?;

    let root = std::fs::canonicalize(&request.root).map_err(|error| {
        RuntimeError::InvalidRequest(format!("cannot resolve managed root: {error}"))
    })?;
    let bridge_script = std::fs::canonicalize(&request.bridge_script).map_err(|error| {
        RuntimeError::InvalidRequest(format!("cannot resolve bridge script: {error}"))
    })?;
    let python =
        find_executable(&request.python).ok_or_else(|| RuntimeError::InvalidExecutable {
            slot: 0,
            path: request.python.clone(),
        })?;
    let rects = compute_layout(
        request.screen_width,
        request.screen_height,
        request.slots.len(),
        request.layout,
    );

    let mut seen_aliases: Vec<String> = Vec::new();
    let mut seen_devices: Vec<usize> = Vec::new();
    let mut identities = Vec::with_capacity(request.slots.len());
    let mut runtime_slots = Vec::with_capacity(request.slots.len());
    for (index, (spec, rect)) in request.slots.iter().zip(rects.iter()).enumerate() {
        validate_alias_arg(&spec.alias)?;
        if let Some(account) = &spec.account {
            validate_alias_arg(account)?;
        }
        let lowered = spec.alias.to_ascii_lowercase();
        if seen_aliases.contains(&lowered) {
            return Err(RuntimeError::InvalidRequest(format!(
                "duplicate player alias: {}",
                spec.alias
            )));
        }
        seen_aliases.push(lowered);
        if spec.device_index >= request.devices.len() {
            return Err(RuntimeError::InvalidRequest(format!(
                "slot {index} references unknown device index {}",
                spec.device_index
            )));
        }
        if seen_devices.contains(&spec.device_index) {
            return Err(RuntimeError::InvalidRequest(
                "one controller/device cannot be assigned to two slots".into(),
            ));
        }
        seen_devices.push(spec.device_index);

        let label = format!("slot-{index}");
        let mut slot = SlotRequest::new(&label, &python, &root);
        slot.devices = vec![spec.device_index];
        slot.env = vec![
            ("DECKSPLIT_SLOT_INDEX".into(), index.to_string()),
            ("DECKSPLIT_SLOT_WIDTH".into(), rect.w.to_string()),
            ("DECKSPLIT_SLOT_HEIGHT".into(), rect.h.to_string()),
            ("DECKSPLIT_SLOT_X".into(), rect.x.to_string()),
            ("DECKSPLIT_SLOT_Y".into(), rect.y.to_string()),
        ];
        slot.args = vec![
            bridge_script.to_string_lossy().into_owned(),
            "--root".into(),
            root.to_string_lossy().into_owned(),
            "launch-player".into(),
            "--base-id".into(),
            request.base_id.clone(),
            "--player-alias".into(),
            spec.alias.clone(),
        ];
        if let Some(server) = &request.server {
            slot.args.push("--server".into());
            slot.args.push(server.clone());
        }
        if let Some(account) = &spec.account {
            slot.args.push("--account".into());
            slot.args.push(account.clone());
        }
        runtime_slots.push(slot);
        identities.push(SessionSlotIdentity {
            index,
            label,
            player_id: spec.player_id.clone(),
            display_name: spec.display_name.clone(),
            alias: spec.alias.clone(),
            device_index: spec.device_index,
            account: spec.account.clone(),
        });
    }

    let runtime_request = RuntimeRequest {
        screen_width: request.screen_width,
        screen_height: request.screen_height,
        layout: request.layout,
        devices: request.devices.clone(),
        slots: runtime_slots,
        config: request.config.clone(),
    };
    let plan = build_plan(&runtime_request)?;
    Ok(SessionPlan {
        plan,
        slots: identities,
    })
}

/// Parse structured bridge events from a combined slot log. Only schema-1 bridge event objects
/// with known event names are accepted; arbitrary child JSON is ignored. No secret fields are
/// exposed: only the event name and the expected nonsecret fields are copied.
pub fn parse_bridge_events(slot_index: usize, log: &str) -> Vec<BridgeEvent> {
    let mut events = Vec::new();
    for line in log.lines() {
        let Ok(value) = serde_json::from_str::<Value>(line.trim()) else {
            continue;
        };
        if value.get("schema_version").and_then(Value::as_u64) != Some(1) {
            continue;
        }
        let Some(name) = value.get("event").and_then(Value::as_str) else {
            continue;
        };
        let allowed = matches!(
            name,
            "prepared" | "starting" | "child_started" | "exited" | "error"
        );
        if !allowed {
            continue;
        }
        let mut payload = serde_json::Map::new();
        if let Some(object) = value.as_object() {
            for key in [
                "bridge_version",
                "base_id",
                "player_alias",
                "instance_id",
                "controlify_detected",
                "controlify_warning",
                "fullscreen",
                "warnings",
                "pid",
                "exit_code",
                "signal",
                "code",
                "message",
            ] {
                if let Some(field) = object.get(key) {
                    payload.insert(key.into(), field.clone());
                }
            }
        }
        events.push(BridgeEvent {
            slot_index,
            event: name.into(),
            payload: Value::Object(payload),
        });
    }
    events
}

/// Read and parse bridge events from a slot log path, returning an empty list if unreadable.
pub fn read_bridge_events(slot_index: usize, log_path: &Path) -> Vec<BridgeEvent> {
    std::fs::read_to_string(log_path)
        .map(|text| parse_bridge_events(slot_index, &text))
        .unwrap_or_default()
}
