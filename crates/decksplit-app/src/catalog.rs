//! Read-only Prism catalog UI state and status helpers.
//!
//! Fixture scenes never touch the filesystem. Only `CatalogMode::Live` requests the worker and
//! writes native preferences; `Synthetic` provides deterministic catalog states for screenshots.

use std::collections::BTreeMap;
use std::path::PathBuf;

use decksplit_prism::{
    CatalogIssue, CatalogScan, CatalogScanError, NativePreferences, PrefsError,
    default_instances_dir, default_prism_dir,
};
use rune::{Image, ImageCache, Latest};

use crate::catalog_install::{PrismInstallState, PrismInstallUi};

pub(crate) use crate::catalog_runtime::{poll_catalog, setup_catalog};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CatalogMode {
    /// M1.5 deterministic fixture lobby; no filesystem or process access.
    Fixture,
    /// Real app mode: read-only Prism scan and atomic native preference writes.
    Live,
    /// Deterministic catalog state for scenes/tests; catalog actions are simulated, never I/O.
    Synthetic,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CatalogStatus {
    Fixture,
    Loading,
    Ready,
    MissingRoot,
    MissingPrism,
    MissingInstances,
    Installing,
    InstallFailed(String),
    Error(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CatalogTone {
    Neutral,
    Success,
    Warning,
    Error,
}

pub struct CatalogMessage {
    pub generation: u64,
    pub root: PathBuf,
    pub scan: Result<CatalogScan, CatalogScanError>,
    pub prefs: Result<Option<NativePreferences>, PrefsError>,
    pub watch: u64,
}

pub struct CatalogUi {
    pub mode: CatalogMode,
    pub root: PathBuf,
    pub root_source: String,
    pub prism_dir: PathBuf,
    pub instances_dir: PathBuf,
    pub status: CatalogStatus,
    pub refreshing: bool,
    pub stale_note: Option<String>,
    pub prism_exe: Option<String>,
    pub issues: Vec<CatalogIssue>,
    pub generated_skipped: usize,
    pub invalid_skipped: usize,
    pub prefs: NativePreferences,
    pub prefs_loaded: bool,
    pub prefs_file_present: Option<bool>,
    pub prefs_error: Option<String>,
    pub images: BTreeMap<String, Image>,
    pub generation: u64,
    pub applied_generation: u64,
    pub scan_started: bool,
    pub fullscreen_synced: bool,
    pub watch_signature: Option<u64>,
    pub next_watch_poll: f64,
    pub latest: Latest<CatalogMessage>,
    pub image_cache: Option<ImageCache>,
    pub install: PrismInstallUi,
}

impl CatalogUi {
    pub fn fixture() -> Self {
        Self {
            mode: CatalogMode::Fixture,
            root: PathBuf::new(),
            root_source: String::new(),
            prism_dir: PathBuf::new(),
            instances_dir: PathBuf::new(),
            status: CatalogStatus::Fixture,
            refreshing: false,
            stale_note: None,
            prism_exe: None,
            issues: Vec::new(),
            generated_skipped: 0,
            invalid_skipped: 0,
            prefs: NativePreferences::default(),
            prefs_loaded: false,
            prefs_file_present: None,
            prefs_error: None,
            images: BTreeMap::new(),
            generation: 0,
            applied_generation: 0,
            scan_started: false,
            fullscreen_synced: false,
            watch_signature: None,
            next_watch_poll: 0.0,
            latest: Latest::default(),
            image_cache: None,
            install: PrismInstallUi::default(),
        }
    }

    pub fn live(root: PathBuf, root_source: impl Into<String>) -> Self {
        let mut catalog = Self::fixture();
        catalog.mode = CatalogMode::Live;
        catalog.root = root;
        catalog.root_source = root_source.into();
        catalog.prism_dir = default_prism_dir(&catalog.root);
        catalog.instances_dir = default_instances_dir(&catalog.root);
        catalog.status = CatalogStatus::Loading;
        catalog
    }

    pub fn synthetic(root: impl Into<PathBuf>, root_source: &str) -> Self {
        let mut catalog = Self::fixture();
        catalog.mode = CatalogMode::Synthetic;
        catalog.root = root.into();
        catalog.root_source = root_source.to_string();
        catalog.prism_dir = default_prism_dir(&catalog.root);
        catalog.instances_dir = default_instances_dir(&catalog.root);
        catalog.status = CatalogStatus::Loading;
        catalog
    }

    pub fn live_ui(&self) -> bool {
        self.mode != CatalogMode::Fixture
    }

    pub fn io_enabled(&self) -> bool {
        self.mode == CatalogMode::Live
    }

    pub fn status_title(&self) -> String {
        match &self.status {
            CatalogStatus::Fixture => "Choose a modpack".into(),
            CatalogStatus::Loading => "Scanning Prism catalog".into(),
            CatalogStatus::Ready => "Choose a modpack".into(),
            CatalogStatus::MissingRoot => "Prism root not found".into(),
            CatalogStatus::MissingPrism => "PrismLauncher folder not found".into(),
            CatalogStatus::MissingInstances => "Prism instances folder not found".into(),
            CatalogStatus::Installing => "Installing Prism Launcher".into(),
            CatalogStatus::InstallFailed(_) => "Prism install failed".into(),
            CatalogStatus::Error(_) => "Prism catalog unavailable".into(),
        }
    }

    pub fn status_detail(&self) -> String {
        match &self.status {
            CatalogStatus::Fixture => "No base instance selected".into(),
            CatalogStatus::Loading => format!("Read-only scan of {}", self.instances_dir.display()),
            CatalogStatus::Ready => "No base instances found; create one in Prism Launcher".into(),
            CatalogStatus::MissingRoot => format!("Expected root: {}", self.root.display()),
            CatalogStatus::MissingPrism => format!("Expected: {}", self.prism_dir.display()),
            CatalogStatus::MissingInstances => {
                format!("Expected: {}", self.instances_dir.display())
            }
            CatalogStatus::Installing => self
                .install
                .progress_label()
                .unwrap_or_else(|| "Preparing latest Prism Launcher install…".into()),
            CatalogStatus::InstallFailed(reason) => reason.clone(),
            CatalogStatus::Error(reason) => reason.clone(),
        }
    }

    pub fn install_progress_label(&self) -> Option<String> {
        self.install.progress_label()
    }

    /// Label for the manual install/retry action offered when Prism is missing or a previous
    /// automatic attempt failed. Hidden when automatic install is disabled (`--no-prism-install`).
    pub fn install_action_label(&self) -> Option<&'static str> {
        if !self.live_ui() || !self.install.enabled || self.install.is_installing() {
            return None;
        }
        match &self.status {
            CatalogStatus::MissingRoot | CatalogStatus::MissingPrism => Some("Install Prism"),
            CatalogStatus::InstallFailed(_) => Some("Retry install"),
            CatalogStatus::Ready | CatalogStatus::MissingInstances
                if self.prism_exe.is_none()
                    && matches!(self.install.state, PrismInstallState::Idle) =>
            {
                Some("Install Prism")
            }
            _ => None,
        }
    }

    pub fn status_summary(&self, pack_count: usize) -> String {
        match &self.status {
            CatalogStatus::Fixture => "Fixture catalog".into(),
            CatalogStatus::Loading => "Scanning read-only Prism catalog…".into(),
            CatalogStatus::MissingRoot => {
                format!("Root folder not found: {}", self.root.display())
            }
            CatalogStatus::MissingPrism => {
                format!(
                    "PrismLauncher folder not found: {}",
                    self.prism_dir.display()
                )
            }
            CatalogStatus::MissingInstances => {
                format!(
                    "Instances folder not found: {}",
                    self.instances_dir.display()
                )
            }
            CatalogStatus::Installing => "Installing latest Prism Launcher from GitHub…".into(),
            CatalogStatus::InstallFailed(reason) => {
                format!("Prism install failed: {reason}")
            }
            CatalogStatus::Error(reason) => format!("Scan failed: {reason}"),
            CatalogStatus::Ready => {
                let mut parts = vec![format!(
                    "{pack_count} base pack{}",
                    if pack_count == 1 { "" } else { "s" }
                )];
                if self.generated_skipped > 0 {
                    parts.push(format!("{} generated hidden", self.generated_skipped));
                }
                if self.invalid_skipped > 0 {
                    parts.push(format!("{} invalid skipped", self.invalid_skipped));
                }
                if !self.issues.is_empty() {
                    parts.push(format!(
                        "{} issue{}",
                        self.issues.len(),
                        if self.issues.len() == 1 { "" } else { "s" }
                    ));
                }
                if self.refreshing {
                    parts.push("refreshing…".into());
                }
                parts.join(" · ")
            }
        }
    }

    pub fn status_headline(&self, pack_count: usize) -> String {
        match &self.status {
            CatalogStatus::Ready => {
                format!("Prism catalog ready · {}", self.status_summary(pack_count))
            }
            CatalogStatus::Loading
            | CatalogStatus::MissingRoot
            | CatalogStatus::MissingPrism
            | CatalogStatus::MissingInstances
            | CatalogStatus::Installing
            | CatalogStatus::InstallFailed(_) => self.status_summary(pack_count),
            CatalogStatus::Error(_) => format!(
                "{} · {}",
                self.status_title(),
                self.status_summary(pack_count)
            ),
            CatalogStatus::Fixture => self.status_summary(pack_count),
        }
    }

    pub fn tone(&self) -> CatalogTone {
        match &self.status {
            CatalogStatus::Fixture | CatalogStatus::Loading | CatalogStatus::Installing => {
                CatalogTone::Neutral
            }
            CatalogStatus::Ready => {
                if self.refreshing || self.stale_note.is_some() || !self.issues.is_empty() {
                    CatalogTone::Warning
                } else {
                    CatalogTone::Success
                }
            }
            CatalogStatus::MissingRoot
            | CatalogStatus::MissingPrism
            | CatalogStatus::MissingInstances
            | CatalogStatus::InstallFailed(_)
            | CatalogStatus::Error(_) => CatalogTone::Error,
        }
    }

    pub fn prefs_status_label(&self) -> String {
        if !self.live_ui() {
            return "Fixture mode: native preferences are not read or written".into();
        }
        if let Some(error) = &self.prefs_error {
            return format!("Not loaded/saved — existing file protected: {error}");
        }
        if !self.prefs_loaded {
            return "Loading…".into();
        }
        match self.prefs_file_present {
            Some(true) => match &self.prefs.last_base_id {
                Some(id) => format!("Loaded · last pack {id}"),
                None => "Loaded · no last pack saved".into(),
            },
            Some(false) => "No file yet · defaults active".into(),
            None => "Loaded".into(),
        }
    }

    pub fn failing_blocker(&self) -> Option<String> {
        match &self.status {
            CatalogStatus::MissingRoot => Some(format!(
                "Prism root not found at {}. Set --root or DECKSPLIT_ROOT; DeckSplit rescans automatically.",
                self.root.display()
            )),
            CatalogStatus::MissingPrism => Some(format!(
                "PrismLauncher folder not found under {}. Install portable Prism; DeckSplit rescans automatically.",
                self.root.display()
            )),
            CatalogStatus::MissingInstances => Some(format!(
                "Prism instances folder not found at {}. Open Prism once; DeckSplit rescans automatically.",
                self.instances_dir.display()
            )),
            CatalogStatus::Loading => {
                Some("Prism catalog is scanning. Wait for the scan to finish.".into())
            }
            CatalogStatus::Installing => Some(
                "Prism Launcher is being installed from GitHub. Wait for extraction and rescan."
                    .into(),
            ),
            CatalogStatus::InstallFailed(reason) => Some(format!(
                "Prism Launcher install failed: {reason}. Retry install or place portable Prism under {}.",
                self.prism_dir.display()
            )),
            CatalogStatus::Error(reason) => Some(format!("Prism catalog scan failed: {reason}")),
            CatalogStatus::Ready if self.stale_note.is_some() && self.issues.is_empty() => None,
            _ => None,
        }
    }
}
