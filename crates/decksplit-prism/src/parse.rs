//! Small read-only parsers for Prism instance files, icons and legacy exclusion state.

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::Value;

use crate::root::safe_component;

const MAX_ICON_BYTES: u64 = 1024 * 1024;
const MAX_LEGACY_BYTES: u64 = 8 * 1024 * 1024;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct InstanceCfg {
    pub name: Option<String>,
    pub icon_key: Option<String>,
    pub launched: bool,
}

pub(crate) fn parse_instance_cfg(path: &Path) -> Result<InstanceCfg, String> {
    let raw = std::fs::read_to_string(path)
        .map_err(|error| format!("cannot read instance.cfg: {error}"))?;
    let mut cfg = InstanceCfg::default();
    for line in raw.lines() {
        let line = line.trim_end_matches('\r');
        if let Some(value) = line.strip_prefix("name=") {
            let value = value.trim().trim_matches('"').trim();
            if !value.is_empty() {
                cfg.name = Some(value.to_string());
            }
        } else if let Some(value) = line.strip_prefix("iconKey=") {
            let value = value.trim().trim_matches('"').trim();
            if !value.is_empty() {
                cfg.icon_key = Some(value.to_string());
            }
        } else if cfg.icon_key.is_none()
            && let Some(value) = line.strip_prefix("icon=")
        {
            let value = value.trim().trim_matches('"').trim();
            if !value.is_empty() {
                cfg.icon_key = Some(value.to_string());
            }
        } else if !cfg.launched
            && let Some(value) = line.split_once('=').and_then(|(key, value)| {
                matches!(
                    key.trim(),
                    "lastLaunchTime" | "lastTimePlayed" | "totalTimePlayed"
                )
                .then_some(value)
            })
        {
            let value = value.trim().trim_matches('"');
            if value.parse::<u64>().is_ok_and(|number| number > 0) {
                cfg.launched = true;
            }
        }
    }
    Ok(cfg)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct PackMetadata {
    pub minecraft_version: Option<String>,
    pub loader: Option<String>,
    pub warnings: Vec<String>,
}

fn component_version(component: &serde_json::Map<String, Value>) -> Option<String> {
    for key in ["version", "cachedVersion"] {
        if let Some(value) = component.get(key).and_then(Value::as_str) {
            let value = value.trim();
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }
    None
}

pub(crate) fn parse_mmc_pack(path: &Path) -> Result<PackMetadata, String> {
    let raw = std::fs::read_to_string(path)
        .map_err(|error| format!("cannot read mmc-pack.json: {error}"))?;
    let doc: Value =
        serde_json::from_str(&raw).map_err(|error| format!("invalid mmc-pack.json: {error}"))?;
    let object = doc
        .as_object()
        .ok_or_else(|| "invalid mmc-pack.json: expected a JSON object".to_string())?;
    let components = match object.get("components") {
        None => {
            let mut out = PackMetadata::default();
            out.warnings
                .push("mmc-pack.json has no components list".into());
            return Ok(out);
        }
        Some(value) => value
            .as_array()
            .ok_or_else(|| "invalid mmc-pack.json: components must be an array".to_string())?,
    };

    let mut minecraft_version = None;
    let mut loaders: Vec<String> = Vec::new();
    for (index, component) in components.iter().enumerate() {
        let component = component
            .as_object()
            .ok_or_else(|| format!("invalid mmc-pack.json: component {index} must be an object"))?;
        let Some(uid) = component.get("uid").and_then(Value::as_str) else {
            continue;
        };
        let version = component_version(component);
        match uid {
            "net.minecraft" => {
                if version.is_some() {
                    minecraft_version = version;
                }
            }
            "net.fabricmc.fabric-loader" => loaders.push(loader_label("Fabric", version)),
            "org.quiltmc.quilt-loader" => loaders.push(loader_label("Quilt", version)),
            "net.neoforged.neoforge" | "net.neoforged" => {
                loaders.push(loader_label("NeoForge", version))
            }
            "net.minecraftforge" => loaders.push(loader_label("Forge", version)),
            "com.mumfrey.liteloader" => loaders.push(loader_label("LiteLoader", version)),
            _ => {}
        }
    }

    let mut warnings = Vec::new();
    if minecraft_version.is_none() {
        warnings.push("missing net.minecraft component version in mmc-pack.json".into());
    }
    if loaders.is_empty() {
        warnings.push("no known mod loader component in mmc-pack.json".into());
    }
    Ok(PackMetadata {
        minecraft_version,
        loader: if loaders.is_empty() {
            None
        } else {
            Some(loaders.join(" + "))
        },
        warnings,
    })
}

fn loader_label(name: &str, version: Option<String>) -> String {
    match version {
        Some(version) => format!("{name} {version}"),
        None => name.to_string(),
    }
}

pub(crate) fn load_icon(prism_dir: &Path, key: &str) -> Result<Option<Vec<u8>>, String> {
    if !safe_component(key) {
        return Err("unsafe icon key contains a path separator or traversal".into());
    }
    let icons_dir = prism_dir.join("icons");
    if let Ok(meta) = std::fs::symlink_metadata(&icons_dir) {
        if meta.file_type().is_symlink() {
            return Err("Prism icons directory is a symlink and was not read".into());
        }
        if !meta.is_dir() {
            return Err("Prism icons path is not a directory".into());
        }
    } else {
        return Ok(None);
    }

    let mut candidates = Vec::new();
    let lower = key.to_ascii_lowercase();
    if lower.ends_with(".png")
        || lower.ends_with(".jpg")
        || lower.ends_with(".jpeg")
        || lower.ends_with(".svg")
        || lower.ends_with(".webp")
    {
        candidates.push(key.to_string());
    } else {
        for ext in ["webp", "png", "jpg", "jpeg", "svg"] {
            candidates.push(format!("{key}.{ext}"));
        }
        candidates.push(key.to_string());
    }

    for candidate in candidates {
        let path = icons_dir.join(&candidate);
        let meta = match std::fs::symlink_metadata(&path) {
            Ok(meta) => meta,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(format!("cannot inspect icon {candidate}: {error}")),
        };
        if meta.file_type().is_symlink() {
            return Err(format!("icon {candidate} is a symlink and was not read"));
        }
        if !meta.is_file() {
            continue;
        }
        if meta.len() > MAX_ICON_BYTES {
            return Err(format!(
                "icon {candidate} is larger than 1 MiB and was ignored"
            ));
        }
        let bytes = std::fs::read(&path)
            .map_err(|error| format!("cannot read icon {candidate}: {error}"))?;
        if !supported_image(&bytes) {
            return Err(format!(
                "icon {candidate} is not a supported PNG, JPEG, WebP or SVG image"
            ));
        }
        return Ok(Some(bytes));
    }
    Ok(None)
}

fn supported_image(bytes: &[u8]) -> bool {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") || bytes.starts_with(b"\xff\xd8\xff") {
        return true;
    }
    if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return true;
    }
    let trimmed = bytes
        .iter()
        .position(|byte| !byte.is_ascii_whitespace())
        .map(|start| &bytes[start..])
        .unwrap_or(&[]);
    let lowered: Vec<u8> = trimmed
        .iter()
        .take(512)
        .map(u8::to_ascii_lowercase)
        .collect();
    let text = String::from_utf8_lossy(&lowered);
    text.starts_with("<?xml") || text.starts_with("<svg")
}

/// Read generated player IDs from legacy v4 state without ever writing it. All generated IDs
/// historically start `decksplit-`; this additionally honors registered IDs to avoid trusting a
/// prefix alone. Invalid legacy state is reported as a nonfatal scan issue.
pub(crate) fn read_legacy_generated_ids(root: &Path) -> (BTreeSet<String>, Vec<String>) {
    let mut ids = BTreeSet::new();
    let mut issues = Vec::new();
    let path = root.join("decksplit-v4.json");
    let meta = match std::fs::symlink_metadata(&path) {
        Ok(meta) => meta,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return (ids, issues),
        Err(error) => {
            issues.push(format!(
                "Legacy v4 state could not be inspected ({error}); only decksplit-* IDs are hidden."
            ));
            return (ids, issues);
        }
    };
    if meta.file_type().is_symlink() {
        issues.push(
            "Legacy v4 state is a symlink and was ignored; only decksplit-* IDs are hidden.".into(),
        );
        return (ids, issues);
    }
    if !meta.is_file() || meta.len() > MAX_LEGACY_BYTES {
        if meta.len() > MAX_LEGACY_BYTES {
            issues.push(
                "Legacy v4 state is larger than 8 MiB and was ignored; only decksplit-* IDs are hidden."
                    .into(),
            );
        }
        return (ids, issues);
    }
    let doc: Value = match std::fs::read_to_string(&path)
        .map_err(|error| error.to_string())
        .and_then(|raw| serde_json::from_str(&raw).map_err(|error| error.to_string()))
    {
        Ok(doc) => doc,
        Err(error) => {
            issues.push(format!(
                "Legacy v4 state could not be read ({error}); only decksplit-* IDs are hidden."
            ));
            return (ids, issues);
        }
    };
    let Some(packs) = doc.get("packs").and_then(Value::as_object) else {
        issues.push("Legacy v4 state has no packs map; only decksplit-* IDs are hidden.".into());
        return (ids, issues);
    };
    for pack in packs.values() {
        let Some(players) = pack.get("players").and_then(Value::as_object) else {
            continue;
        };
        for player in players.values() {
            if let Some(id) = player.get("id").and_then(Value::as_str)
                && safe_component(id)
            {
                ids.insert(id.to_string());
            }
        }
    }
    (ids, issues)
}
