//! Automatic Prism Launcher download, verification and safe extraction into `PrismLauncher/`.

use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use decksplit_platform::Sha256;

use crate::archive::extract_and_place;
use crate::release::{
    DOWNLOAD_ORIGIN, InstallError, PrismRelease, RELEASES_URL, select_latest_release,
};
use crate::root::{default_prism_dir, detect_prism_executable};

static STAGE_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InstallPhase {
    CheckingRelease,
    Downloading {
        release: String,
        asset: String,
        downloaded: u64,
        total: Option<u64>,
    },
    Verifying {
        release: String,
    },
    Extracting {
        release: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrismInstallOutcome {
    pub release: String,
    pub asset: String,
    pub executable: String,
    pub prism_dir: PathBuf,
    /// True when an existing `PrismLauncher/` directory was preserved and merged into.
    pub merged: bool,
}

struct Stage {
    path: PathBuf,
}

impl Drop for Stage {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn io_error(path: &Path, error: std::io::Error) -> InstallError {
    InstallError::Io {
        path: path.to_path_buf(),
        reason: error.to_string(),
    }
}

fn unsafe_path(path: &Path, reason: impl Into<String>) -> InstallError {
    InstallError::UnsafePath {
        path: path.to_path_buf(),
        reason: reason.into(),
    }
}

/// True when the managed root lacks a usable portable Prism executable. Symlinked or malformed
/// managed paths are reported explicitly instead of being followed or silently replaced.
pub fn prism_install_needed(root: &Path) -> Result<bool, InstallError> {
    match fs::symlink_metadata(root) {
        Ok(meta) if meta.file_type().is_symlink() => {
            return Err(unsafe_path(root, "managed root is a symlink"));
        }
        Ok(meta) if !meta.is_dir() => {
            return Err(unsafe_path(root, "managed root is not a directory"));
        }
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(true),
        Err(error) => return Err(io_error(root, error)),
    }
    let prism = default_prism_dir(root);
    match fs::symlink_metadata(&prism) {
        Ok(meta) if meta.file_type().is_symlink() => {
            return Err(unsafe_path(&prism, "PrismLauncher is a symlink"));
        }
        Ok(meta) if meta.is_dir() => {}
        Ok(_) => return Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(true),
        Err(error) => return Err(io_error(&prism, error)),
    }
    match detect_prism_executable(root) {
        Ok(Some(_)) => Ok(false),
        Ok(None) => Ok(true),
        Err(reason) => Err(unsafe_path(&prism, reason)),
    }
}

fn ensure_root_ready(root: &Path) -> Result<(), InstallError> {
    match fs::symlink_metadata(root) {
        Ok(meta) if meta.file_type().is_symlink() => {
            Err(unsafe_path(root, "managed root is a symlink"))
        }
        Ok(meta) if meta.is_dir() => Ok(()),
        Ok(_) => Err(unsafe_path(root, "managed root is not a directory")),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            fs::create_dir_all(root).map_err(|error| io_error(root, error))
        }
        Err(error) => Err(io_error(root, error)),
    }
}

fn check_installable(root: &Path) -> Result<(), InstallError> {
    if !prism_install_needed(root)? {
        return Err(InstallError::AlreadyInstalled(default_prism_dir(root)));
    }
    ensure_root_ready(root)
}

fn create_stage(root: &Path) -> Result<Stage, InstallError> {
    let id = STAGE_COUNTER.fetch_add(1, Ordering::Relaxed);
    let path = root.join(format!(
        ".decksplit-prism-install-{}-{id}",
        std::process::id()
    ));
    fs::create_dir(&path).map_err(|error| io_error(&path, error))?;
    Ok(Stage { path })
}

fn http_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .user_agent("DeckSplit/0.1")
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_per_read(Some(Duration::from_secs(60)))
        .max_redirects(10)
        .build()
        .into()
}

fn fetch_latest_release(agent: &ureq::Agent) -> Result<PrismRelease, InstallError> {
    let mut response = agent
        .get(RELEASES_URL)
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|error| InstallError::Network(format!("release lookup: {error}")))?;
    let body = response
        .body_mut()
        .with_config()
        .limit(16 * 1024 * 1024)
        .read_to_string()
        .map_err(|error| InstallError::Network(format!("reading release list: {error}")))?;
    select_latest_release(&body)
}

/// Fetch the latest stable Prism Launcher release and install it into `<root>/PrismLauncher`.
pub fn install_latest_prism(
    root: &Path,
    progress: &mut dyn FnMut(InstallPhase),
) -> Result<PrismInstallOutcome, InstallError> {
    check_installable(root)?;
    progress(InstallPhase::CheckingRelease);
    let agent = http_agent();
    let release = fetch_latest_release(&agent)?;
    install_release_with_agent(root, &release, &agent, progress)
}

/// Install a release description previously selected by the GitHub parser (or a local test server).
pub fn install_prism_release(
    root: &Path,
    release: &PrismRelease,
    progress: &mut dyn FnMut(InstallPhase),
) -> Result<PrismInstallOutcome, InstallError> {
    check_installable(root)?;
    let agent = http_agent();
    install_release_with_agent(root, release, &agent, progress)
}

/// Extract a local Prism portable archive into `<root>/PrismLauncher` for offline tests/tools.
pub fn install_prism_archive(
    root: &Path,
    archive: &Path,
) -> Result<PrismInstallOutcome, InstallError> {
    check_installable(root)?;
    let stage = create_stage(root)?;
    extract_and_place(root, archive, &stage.path, "local archive")
}

fn install_release_with_agent(
    root: &Path,
    release: &PrismRelease,
    agent: &ureq::Agent,
    progress: &mut dyn FnMut(InstallPhase),
) -> Result<PrismInstallOutcome, InstallError> {
    if !release.download_url.starts_with(DOWNLOAD_ORIGIN)
        && !release.download_url.starts_with("http://127.0.0.1:")
    {
        return Err(InstallError::InvalidAsset(format!(
            "unexpected download origin in {:?}",
            release.download_url
        )));
    }
    let stage = create_stage(root)?;
    let archive = stage.path.join("download.tar.gz");
    let mut response = agent
        .get(&release.download_url)
        .header("Accept", "application/octet-stream")
        .call()
        .map_err(|error| {
            InstallError::Network(format!("downloading {}: {error}", release.asset_name))
        })?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&archive)
        .map_err(|error| io_error(&archive, error))?;
    let mut reader = response.body_mut().as_reader();
    let mut hasher = Sha256::new();
    let mut downloaded = 0u64;
    let mut buffer = vec![0u8; 1024 * 1024];
    progress(InstallPhase::Downloading {
        release: release.tag.clone(),
        asset: release.asset_name.clone(),
        downloaded: 0,
        total: release.size,
    });
    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|error| InstallError::Network(format!("download read failed: {error}")))?;
        if read == 0 {
            break;
        }
        downloaded += read as u64;
        if let Some(expected) = release.size
            && downloaded > expected
        {
            return Err(InstallError::SizeMismatch {
                expected,
                actual: downloaded,
            });
        }
        file.write_all(&buffer[..read])
            .map_err(|error| io_error(&archive, error))?;
        hasher.update(&buffer[..read]);
        progress(InstallPhase::Downloading {
            release: release.tag.clone(),
            asset: release.asset_name.clone(),
            downloaded,
            total: release.size,
        });
    }
    drop(file);
    if let Some(expected) = release.size
        && downloaded != expected
    {
        return Err(InstallError::SizeMismatch {
            expected,
            actual: downloaded,
        });
    }
    progress(InstallPhase::Verifying {
        release: release.tag.clone(),
    });
    let actual = hasher.finalize_hex();
    if let Some(expected) = &release.sha256
        && &actual != expected
    {
        return Err(InstallError::DigestMismatch {
            expected: expected.clone(),
            actual,
        });
    }
    progress(InstallPhase::Extracting {
        release: release.tag.clone(),
    });
    let mut outcome = extract_and_place(root, &archive, &stage.path, &release.tag)?;
    outcome.asset = release.asset_name.clone();
    Ok(outcome)
}
