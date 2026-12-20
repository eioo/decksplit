//! Versioned native preferences stored separately from legacy v4 state.
//!
//! Writes are locked, fsynced, mode 0600 and atomically renamed. Invalid or newer-schema files
//! are reported and never rewritten.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use decksplit_core::geometry::LayoutChoice;
use decksplit_core::{validate_alias, validate_server};
use serde::{Deserialize, Serialize};

use crate::root::safe_component;

pub const NATIVE_PREFERENCES_FILE: &str = "decksplit-native.json";
pub const NATIVE_SCHEMA_VERSION: u32 = 1;
const MAX_PREFERENCES_BYTES: u64 = 1024 * 1024;
const LOCK_FILE: &str = ".decksplit-native.lock";

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn default_layout() -> LayoutChoice {
    LayoutChoice::Automatic
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativePreferences {
    pub schema_version: u32,
    #[serde(default)]
    pub last_base_id: Option<String>,
    #[serde(default)]
    pub players: Vec<NativePlayer>,
    #[serde(default)]
    pub controller_bindings: Vec<NativeControllerBinding>,
    #[serde(default)]
    pub pack_preferences: BTreeMap<String, PackPreference>,
}

impl Default for NativePreferences {
    fn default() -> Self {
        Self {
            schema_version: NATIVE_SCHEMA_VERSION,
            last_base_id: None,
            players: Vec::new(),
            controller_bindings: Vec::new(),
            pack_preferences: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativePlayer {
    pub id: String,
    pub display_name: String,
    pub offline_alias: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeControllerBinding {
    pub fingerprint_kind: String,
    pub fingerprint: String,
    pub player_id: String,
    #[serde(default)]
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackPreference {
    #[serde(default = "default_layout")]
    pub layout: LayoutChoice,
    #[serde(default)]
    pub server: Option<String>,
}

impl Default for PackPreference {
    fn default() -> Self {
        Self {
            layout: default_layout(),
            server: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PrefsError {
    RootMissing(PathBuf),
    UnsafePath { path: PathBuf, reason: String },
    Io { path: PathBuf, reason: String },
    InvalidJson(String),
    Invalid(String),
    UnsupportedSchema { found: u64 },
    WouldOverwriteInvalid(String),
}

impl fmt::Display for PrefsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RootMissing(path) => write!(
                formatter,
                "DeckSplit root does not exist yet: {}",
                path.display()
            ),
            Self::UnsafePath { path, reason } => {
                write!(
                    formatter,
                    "Unsafe preferences path {}: {reason}",
                    path.display()
                )
            }
            Self::Io { path, reason } => {
                write!(
                    formatter,
                    "Preferences I/O failed at {}: {reason}",
                    path.display()
                )
            }
            Self::InvalidJson(reason) => write!(formatter, "Invalid preferences JSON: {reason}"),
            Self::Invalid(reason) => write!(formatter, "Invalid preferences: {reason}"),
            Self::UnsupportedSchema { found } => write!(
                formatter,
                "Unsupported preferences schema {found}; this build supports schema {NATIVE_SCHEMA_VERSION} and will not rewrite it"
            ),
            Self::WouldOverwriteInvalid(reason) => write!(
                formatter,
                "Existing preferences were not rewritten because they are invalid: {reason}"
            ),
        }
    }
}

impl std::error::Error for PrefsError {}

pub fn preferences_path(root: &Path) -> PathBuf {
    root.join(NATIVE_PREFERENCES_FILE)
}

fn validate_preferences(prefs: &NativePreferences) -> Result<(), PrefsError> {
    if prefs.schema_version != NATIVE_SCHEMA_VERSION {
        return Err(PrefsError::Invalid(format!(
            "schema_version must be {NATIVE_SCHEMA_VERSION}"
        )));
    }
    if let Some(id) = &prefs.last_base_id
        && !safe_component(id)
    {
        return Err(PrefsError::Invalid(format!(
            "last_base_id is not a safe instance ID: {id:?}"
        )));
    }
    for id in prefs.pack_preferences.keys() {
        if !safe_component(id) {
            return Err(PrefsError::Invalid(format!(
                "pack preference key is not a safe instance ID: {id:?}"
            )));
        }
    }
    for preference in prefs.pack_preferences.values() {
        if let Some(server) = &preference.server {
            validate_server(server).map_err(PrefsError::Invalid)?;
        }
    }
    let mut player_ids = BTreeSet::new();
    let mut aliases = BTreeSet::new();
    for player in &prefs.players {
        if player.id.trim().is_empty() || !player_ids.insert(player.id.as_str()) {
            return Err(PrefsError::Invalid(format!(
                "duplicate or empty player ID {:?}",
                player.id
            )));
        }
        validate_alias(&player.offline_alias).map_err(PrefsError::Invalid)?;
        if !aliases.insert(player.offline_alias.to_ascii_lowercase()) {
            return Err(PrefsError::Invalid(format!(
                "duplicate offline alias {:?}",
                player.offline_alias
            )));
        }
    }
    let mut fingerprints = BTreeSet::new();
    for binding in &prefs.controller_bindings {
        if binding.fingerprint_kind.trim().is_empty() || binding.fingerprint.trim().is_empty() {
            return Err(PrefsError::Invalid(
                "controller binding needs fingerprint_kind and fingerprint".into(),
            ));
        }
        let key = (
            binding.fingerprint_kind.as_str(),
            binding.fingerprint.as_str(),
            binding.player_id.as_str(),
        );
        if !fingerprints.insert(key) {
            return Err(PrefsError::Invalid(format!(
                "duplicate controller binding for {:?} and player {:?}",
                binding.fingerprint, binding.player_id
            )));
        }
        if !player_ids.contains(binding.player_id.as_str()) {
            return Err(PrefsError::Invalid(format!(
                "controller binding refers to unknown player {:?}",
                binding.player_id
            )));
        }
    }
    Ok(())
}

pub fn load_preferences(root: &Path) -> Result<Option<NativePreferences>, PrefsError> {
    let path = preferences_path(root);
    let meta = match fs::symlink_metadata(&path) {
        Ok(meta) => meta,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(PrefsError::Io {
                path,
                reason: error.to_string(),
            });
        }
    };
    if meta.file_type().is_symlink() {
        return Err(PrefsError::UnsafePath {
            path,
            reason: "preferences file is a symlink and was not read".into(),
        });
    }
    if !meta.is_file() {
        return Err(PrefsError::Invalid(
            "preferences path is not a regular file".into(),
        ));
    }
    if meta.len() > MAX_PREFERENCES_BYTES {
        return Err(PrefsError::Invalid(
            "preferences file is larger than 1 MiB".into(),
        ));
    }
    let raw = fs::read_to_string(&path).map_err(|error| PrefsError::Io {
        path: path.clone(),
        reason: error.to_string(),
    })?;
    let value: serde_json::Value =
        serde_json::from_str(&raw).map_err(|error| PrefsError::InvalidJson(error.to_string()))?;
    let object = value
        .as_object()
        .ok_or_else(|| PrefsError::InvalidJson("expected a JSON object".into()))?;
    let schema = object
        .get("schema_version")
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| PrefsError::Invalid("schema_version must be a positive integer".into()))?;
    if schema != u64::from(NATIVE_SCHEMA_VERSION) {
        return Err(PrefsError::UnsupportedSchema { found: schema });
    }
    let prefs: NativePreferences = serde_json::from_value(value)
        .map_err(|error| PrefsError::InvalidJson(error.to_string()))?;
    validate_preferences(&prefs)?;
    Ok(Some(prefs))
}

pub fn save_preferences(root: &Path, prefs: &NativePreferences) -> Result<(), PrefsError> {
    validate_preferences(prefs)?;
    let root_meta = fs::metadata(root).map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            PrefsError::RootMissing(root.to_path_buf())
        } else {
            PrefsError::Io {
                path: root.to_path_buf(),
                reason: error.to_string(),
            }
        }
    })?;
    if !root_meta.is_dir() {
        return Err(PrefsError::RootMissing(root.to_path_buf()));
    }

    let lock_path = root.join(LOCK_FILE);
    if let Ok(meta) = fs::symlink_metadata(&lock_path)
        && meta.file_type().is_symlink()
    {
        return Err(PrefsError::UnsafePath {
            path: lock_path,
            reason: "preferences lock is a symlink".into(),
        });
    }
    let lock_file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .mode(0o600)
        .open(&lock_path)
        .map_err(|error| PrefsError::Io {
            path: lock_path.clone(),
            reason: error.to_string(),
        })?;
    lock_file.lock().map_err(|error| PrefsError::Io {
        path: lock_path.clone(),
        reason: error.to_string(),
    })?;

    let path = preferences_path(root);
    if let Ok(meta) = fs::symlink_metadata(&path) {
        if meta.file_type().is_symlink() {
            return Err(PrefsError::UnsafePath {
                path,
                reason: "preferences file is a symlink and was not rewritten".into(),
            });
        }
        if !meta.is_file() {
            return Err(PrefsError::WouldOverwriteInvalid(
                "preferences path is not a regular file".into(),
            ));
        }
        if let Err(error) = load_preferences(root) {
            return Err(PrefsError::WouldOverwriteInvalid(error.to_string()));
        }
    }

    let mut bytes = serde_json::to_vec_pretty(prefs)
        .map_err(|error| PrefsError::InvalidJson(error.to_string()))?;
    bytes.push(b'\n');
    let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp = root.join(format!(
        ".decksplit-native-{}-{counter}.tmp",
        std::process::id()
    ));
    let write_result = (|| -> Result<(), PrefsError> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temp)
            .map_err(|error| PrefsError::Io {
                path: temp.clone(),
                reason: error.to_string(),
            })?;
        file.write_all(&bytes).map_err(|error| PrefsError::Io {
            path: temp.clone(),
            reason: error.to_string(),
        })?;
        file.flush().map_err(|error| PrefsError::Io {
            path: temp.clone(),
            reason: error.to_string(),
        })?;
        file.sync_all().map_err(|error| PrefsError::Io {
            path: temp.clone(),
            reason: error.to_string(),
        })?;
        fs::set_permissions(&temp, fs::Permissions::from_mode(0o600)).map_err(|error| {
            PrefsError::Io {
                path: temp.clone(),
                reason: error.to_string(),
            }
        })?;
        fs::rename(&temp, &path).map_err(|error| PrefsError::Io {
            path: path.clone(),
            reason: error.to_string(),
        })?;
        Ok(())
    })();
    if write_result.is_err() {
        let _ = fs::remove_file(&temp);
        return write_result;
    }
    if let Ok(directory) = File::open(root) {
        let _ = directory.sync_all();
    }
    Ok(())
}
