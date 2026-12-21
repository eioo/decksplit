//! Read-only discovery of Prism base instances.

use std::collections::BTreeSet;
use std::fmt;
use std::path::{Path, PathBuf};

use decksplit_core::BasePack;

use crate::parse::{
    InstanceCfg, load_icon, parse_instance_cfg, parse_mmc_pack, read_legacy_generated_ids,
};
use crate::root::{
    default_instances_dir, default_prism_dir, detect_prism_executable, reject_symlink,
    safe_component,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CatalogAvailability {
    Ready,
    MissingRoot,
    MissingPrism,
    MissingInstances,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogIssue {
    pub instance_id: Option<String>,
    pub message: String,
}

impl CatalogIssue {
    pub fn diagnostic(&self) -> String {
        match &self.instance_id {
            Some(id) => format!("{id}: {}", self.message),
            None => self.message.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogIcon {
    pub key: String,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogPack {
    pub id: String,
    pub name: String,
    pub minecraft: String,
    pub loader: String,
    /// `None` means metadata is not available yet; never guessed from a filename.
    pub controlify: Option<bool>,
    pub started: bool,
    pub icon: Option<CatalogIcon>,
}

impl CatalogPack {
    pub fn to_base_pack(&self) -> BasePack {
        BasePack {
            id: self.id.clone(),
            name: self.name.clone(),
            minecraft: self.minecraft.clone(),
            loader: self.loader.clone(),
            controlify: self.controlify,
            started: self.started,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogScan {
    pub availability: CatalogAvailability,
    pub root: PathBuf,
    pub prism_dir: PathBuf,
    pub instances_dir: PathBuf,
    pub prism_exe: Option<String>,
    pub packs: Vec<CatalogPack>,
    pub issues: Vec<CatalogIssue>,
    pub generated_skipped: usize,
    pub invalid_skipped: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CatalogScanError {
    UnsafePath { path: PathBuf, reason: String },
    Io { path: PathBuf, reason: String },
}

impl fmt::Display for CatalogScanError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsafePath { path, reason } => {
                write!(formatter, "Unsafe Prism path {}: {reason}", path.display())
            }
            Self::Io { path, reason } => {
                write!(formatter, "Cannot read {}: {reason}", path.display())
            }
        }
    }
}

impl std::error::Error for CatalogScanError {}

fn unsafe_path(path: &Path, reason: impl Into<String>) -> CatalogScanError {
    CatalogScanError::UnsafePath {
        path: path.to_path_buf(),
        reason: reason.into(),
    }
}

fn ensure_managed_dir(path: &Path) -> Result<bool, CatalogScanError> {
    match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => Err(unsafe_path(
            path,
            "managed Prism path is a symlink and is not followed",
        )),
        Ok(meta) if meta.is_dir() => Ok(true),
        Ok(_) => Ok(false),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(CatalogScanError::Io {
            path: path.to_path_buf(),
            reason: error.to_string(),
        }),
    }
}

fn base_scan(root: &Path) -> CatalogScan {
    CatalogScan {
        availability: CatalogAvailability::Ready,
        root: root.to_path_buf(),
        prism_dir: default_prism_dir(root),
        instances_dir: default_instances_dir(root),
        prism_exe: None,
        packs: Vec::new(),
        issues: Vec::new(),
        generated_skipped: 0,
        invalid_skipped: 0,
    }
}

pub fn scan_catalog(root: &Path) -> Result<CatalogScan, CatalogScanError> {
    let mut scan = base_scan(root);

    let root_meta = match std::fs::metadata(root) {
        Ok(meta) => meta,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            scan.availability = CatalogAvailability::MissingRoot;
            return Ok(scan);
        }
        Err(error) => {
            return Err(CatalogScanError::Io {
                path: root.to_path_buf(),
                reason: error.to_string(),
            });
        }
    };
    if !root_meta.is_dir() {
        scan.availability = CatalogAvailability::MissingRoot;
        return Ok(scan);
    }

    if !ensure_managed_dir(&scan.prism_dir)? {
        scan.availability = CatalogAvailability::MissingPrism;
        return Ok(scan);
    }
    if let Err(reason) = reject_symlink(&scan.prism_dir, "PrismLauncher") {
        return Err(unsafe_path(&scan.prism_dir, reason));
    }

    match detect_prism_executable(root) {
        Ok(exe) => scan.prism_exe = exe,
        Err(reason) => scan.issues.push(CatalogIssue {
            instance_id: None,
            message: format!("Open Prism unavailable: {reason}"),
        }),
    }

    let (legacy_ids, legacy_issues) = read_legacy_generated_ids(root);
    for message in legacy_issues {
        scan.issues.push(CatalogIssue {
            instance_id: None,
            message,
        });
    }

    if !ensure_managed_dir(&scan.instances_dir)? {
        scan.availability = CatalogAvailability::MissingInstances;
        return Ok(scan);
    }
    if let Err(reason) = reject_symlink(&scan.instances_dir, "Prism instances directory") {
        return Err(unsafe_path(&scan.instances_dir, reason));
    }

    let entries = std::fs::read_dir(&scan.instances_dir).map_err(|error| CatalogScanError::Io {
        path: scan.instances_dir.clone(),
        reason: error.to_string(),
    })?;
    let mut dirs = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| CatalogScanError::Io {
            path: scan.instances_dir.clone(),
            reason: error.to_string(),
        })?;
        dirs.push(entry.path());
    }
    dirs.sort_by(|a, b| a.file_name().cmp(&b.file_name()));

    for path in dirs {
        let Some(id) = path.file_name().and_then(|name| name.to_str()) else {
            scan.invalid_skipped += 1;
            scan.issues.push(CatalogIssue {
                instance_id: None,
                message: "Skipped a Prism instance whose name is not valid UTF-8.".into(),
            });
            continue;
        };
        if !safe_component(id) {
            scan.invalid_skipped += 1;
            scan.issues.push(CatalogIssue {
                instance_id: None,
                message: format!("Skipped unsafe instance ID {id:?}."),
            });
            continue;
        }
        // Prism creates internal hidden/temp folders (for example `.tmp`) inside `instances/`.
        // They are not user packs, so ignore them without counting or reporting an issue.
        if id.starts_with('.') {
            continue;
        }
        if is_generated_id(id, &legacy_ids) {
            scan.generated_skipped += 1;
            continue;
        }
        let meta = match std::fs::symlink_metadata(&path) {
            Ok(meta) => meta,
            Err(error) => {
                scan.invalid_skipped += 1;
                scan.issues
                    .push(issue(id, format!("cannot inspect instance: {error}")));
                continue;
            }
        };
        if meta.file_type().is_symlink() {
            scan.invalid_skipped += 1;
            scan.issues.push(issue(
                id,
                "instance directory is a symlink and was skipped safely".into(),
            ));
            continue;
        }
        if !meta.is_dir() {
            continue;
        }
        match read_instance(&scan.prism_dir, id, &path) {
            Ok((pack, warnings)) => {
                scan.packs.push(pack);
                for warning in warnings {
                    scan.issues.push(issue(id, warning));
                }
            }
            Err(reason) => {
                scan.invalid_skipped += 1;
                scan.issues.push(issue(id, reason));
            }
        }
    }

    Ok(scan)
}

fn is_generated_id(id: &str, legacy_ids: &BTreeSet<String>) -> bool {
    id.starts_with("decksplit-") || legacy_ids.contains(id)
}

fn issue(instance_id: &str, message: String) -> CatalogIssue {
    CatalogIssue {
        instance_id: Some(instance_id.to_string()),
        message,
    }
}

fn detect_started(instance: &Path, cfg: &InstanceCfg) -> bool {
    if cfg.launched {
        return true;
    }
    for game_name in ["minecraft", ".minecraft"] {
        let logs = instance.join(game_name).join("logs");
        let Ok(meta) = std::fs::symlink_metadata(&logs) else {
            continue;
        };
        if meta.file_type().is_symlink() || !meta.is_dir() {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(&logs) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = std::fs::symlink_metadata(&path) else {
                continue;
            };
            if meta.file_type().is_symlink() || !meta.is_file() {
                continue;
            }
            if entry.file_name().to_string_lossy().ends_with(".log") {
                return true;
            }
        }
    }
    false
}

fn read_instance(
    prism_dir: &Path,
    id: &str,
    instance: &Path,
) -> Result<(CatalogPack, Vec<String>), String> {
    let cfg_path = instance.join("instance.cfg");
    let cfg_meta = std::fs::symlink_metadata(&cfg_path)
        .map_err(|_| "missing instance.cfg; not a Prism instance".to_string())?;
    if cfg_meta.file_type().is_symlink() {
        return Err("instance.cfg is a symlink and was skipped safely".into());
    }
    if !cfg_meta.is_file() {
        return Err("instance.cfg is not a regular file".into());
    }
    let cfg = parse_instance_cfg(&cfg_path)?;
    let started = detect_started(instance, &cfg);

    let pack_path = instance.join("mmc-pack.json");
    let pack_meta =
        std::fs::symlink_metadata(&pack_path).map_err(|_| "missing mmc-pack.json".to_string())?;
    if pack_meta.file_type().is_symlink() {
        return Err("mmc-pack.json is a symlink and was skipped safely".into());
    }
    if !pack_meta.is_file() {
        return Err("mmc-pack.json is not a regular file".into());
    }
    let metadata = parse_mmc_pack(&pack_path)?;

    let mut warnings = metadata.warnings;
    let name = match cfg.name {
        Some(name) => name,
        None => {
            warnings.push("instance.cfg has no name; using stable ID as display name".into());
            id.to_string()
        }
    };
    let icon = match cfg.icon_key {
        Some(key) => match load_icon(prism_dir, &key) {
            Ok(bytes) => bytes.map(|bytes| CatalogIcon { key, bytes }),
            Err(reason) => {
                warnings.push(format!("icon ignored: {reason}"));
                None
            }
        },
        None => None,
    };

    let pack = CatalogPack {
        id: id.to_string(),
        name,
        minecraft: match metadata.minecraft_version {
            Some(version) => format!("Minecraft {version}"),
            None => "Minecraft version unknown".into(),
        },
        loader: metadata
            .loader
            .unwrap_or_else(|| "Unknown loader".to_string()),
        controlify: crate::controlify::detect_controlify(instance),
        started,
        icon,
    };
    Ok((pack, warnings))
}
