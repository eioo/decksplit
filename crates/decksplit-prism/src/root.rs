//! Root selection, safe managed-path checks and portable Prism executable detection.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use std::os::unix::fs::PermissionsExt;

pub const ROOT_ENV: &str = "DECKSPLIT_ROOT";
pub const DEFAULT_ROOT_DIR: &str = "data";
pub const LEGACY_ROOT_DIR: &str = "partydeck-minecraft";
const PRISM_DIR: &str = "PrismLauncher";
pub(crate) const PRISM_EXECUTABLES: [&str; 2] = ["PrismLauncher", "prismlauncher"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RootConfig {
    pub root: PathBuf,
    pub from_env: bool,
}

/// Resolve the app root without touching the environment: an explicit override wins, otherwise
/// `<executable directory>/data`. If the executable path is unavailable, fall back to `./data`.
/// Kept pure so tests do not mutate process-global environment.
pub fn resolve_root(executable: Option<&Path>, override_root: Option<&Path>) -> RootConfig {
    if let Some(root) = override_root.filter(|path| !path.as_os_str().is_empty()) {
        return RootConfig {
            root: root.to_path_buf(),
            from_env: true,
        };
    }
    let base_dir = executable
        .and_then(Path::parent)
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    RootConfig {
        root: base_dir.join(DEFAULT_ROOT_DIR),
        from_env: false,
    }
}

pub fn root_from_env() -> RootConfig {
    let executable = std::env::current_exe().ok();
    let override_root = std::env::var_os(ROOT_ENV).map(PathBuf::from);
    resolve_root(executable.as_deref(), override_root.as_deref())
}

/// Move the legacy default `<executable dir>/partydeck-minecraft` root to the new default
/// `<executable dir>/data` when `data` does not exist yet. User data inside the legacy root is
/// preserved byte-for-byte by the same-directory rename. Never follows symlinks, never replaces
/// an existing `data` directory, and never touches an explicit override root.
pub fn migrate_legacy_default_root(
    executable: Option<&Path>,
) -> Result<Option<(PathBuf, PathBuf)>, String> {
    let Some(base_dir) = executable
        .and_then(Path::parent)
        .filter(|parent| !parent.as_os_str().is_empty())
    else {
        return Ok(None);
    };
    let current = base_dir.join(DEFAULT_ROOT_DIR);
    match std::fs::symlink_metadata(&current) {
        Ok(_) => return Ok(None),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(format!(
                "Cannot inspect default root {}: {error}",
                current.display()
            ));
        }
    }
    let legacy = base_dir.join(LEGACY_ROOT_DIR);
    let meta = match std::fs::symlink_metadata(&legacy) {
        Ok(meta) => meta,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(format!(
                "Cannot inspect legacy root {}: {error}",
                legacy.display()
            ));
        }
    };
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Ok(None);
    }
    std::fs::rename(&legacy, &current).map_err(|error| {
        format!(
            "Cannot move legacy root {} to {}: {error}",
            legacy.display(),
            current.display()
        )
    })?;
    Ok(Some((legacy, current)))
}

/// Legacy default root path beside the executable, used for an in-place fallback when migration
/// fails so existing Prism/player data stays reachable.
pub fn legacy_default_root(executable: Option<&Path>) -> Option<PathBuf> {
    executable
        .and_then(Path::parent)
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(|parent| parent.join(LEGACY_ROOT_DIR))
}

pub fn default_prism_dir(root: &Path) -> PathBuf {
    root.join(PRISM_DIR)
}

pub fn default_instances_dir(root: &Path) -> PathBuf {
    default_prism_dir(root).join("instances")
}

/// A safe stable ID is one path component and never traversal or a separator.
pub fn safe_component(value: &str) -> bool {
    !value.is_empty()
        && value != "."
        && value != ".."
        && !value.contains('/')
        && !value.contains('\\')
        && !value.contains('\0')
}

pub(crate) fn is_symlink(path: &Path) -> Result<bool, String> {
    match std::fs::symlink_metadata(path) {
        Ok(meta) => Ok(meta.file_type().is_symlink()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(format!("Cannot inspect {}: {error}", path.display())),
    }
}

pub(crate) fn reject_symlink(path: &Path, label: &str) -> Result<(), String> {
    if is_symlink(path)? {
        return Err(format!(
            "{label} is a symlink, which DeckSplit does not follow safely: {}",
            path.display()
        ));
    }
    Ok(())
}

/// Detect exactly one executable portable Prism binary inside the managed `PrismLauncher/`
/// directory. Missing or ambiguous entries return `None`/an actionable error without guessing.
pub fn detect_prism_executable(root: &Path) -> Result<Option<String>, String> {
    let prism = default_prism_dir(root);
    match std::fs::symlink_metadata(&prism) {
        Ok(meta) => {
            if meta.file_type().is_symlink() {
                return Err(format!(
                    "PrismLauncher is a symlink and is not followed: {}",
                    prism.display()
                ));
            }
            if !meta.is_dir() {
                return Ok(None);
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(format!("Cannot inspect {}: {error}", prism.display()));
        }
    }

    let mut matches = Vec::new();
    for name in PRISM_EXECUTABLES {
        let candidate = prism.join(name);
        let Ok(meta) = std::fs::symlink_metadata(&candidate) else {
            continue;
        };
        if meta.file_type().is_symlink() || !meta.is_file() {
            continue;
        }
        if meta.permissions().mode() & 0o111 != 0 {
            matches.push(name.to_string());
        }
    }
    match matches.len() {
        0 => Ok(None),
        1 => Ok(matches.pop()),
        _ => Err(format!(
            "Cannot safely identify one Prism executable in {}; found {}",
            prism.display(),
            matches.join(", ")
        )),
    }
}

/// Launch the detected portable Prism executable with its own managed working directory.
/// Returns after spawning; a small detached waiter reaps the child. No Minecraft launch is
/// involved and no Prism file is modified by DeckSplit.
pub fn launch_prism(root: &Path) -> Result<String, String> {
    let Some(name) = detect_prism_executable(root)? else {
        return Err(format!(
            "Portable Prism Launcher executable was not found under {}",
            default_prism_dir(root).display()
        ));
    };
    let prism = default_prism_dir(root);
    let executable = prism.join(&name);
    let mut child = Command::new(&executable)
        .current_dir(&prism)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("Could not start {}: {error}", executable.display()))?;
    let _ = std::thread::Builder::new()
        .name("prism-reaper".into())
        .spawn(move || {
            let _ = child.wait();
        });
    Ok(name)
}
