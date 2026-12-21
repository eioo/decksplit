//! Automatic Prism Launcher install state, background worker and UI polling for live mode.

use std::sync::{Arc, Mutex};
use std::thread;

use decksplit_prism::{InstallPhase, install_latest_prism, prism_install_needed};
use rune::{LiveRegion, Tx, Waker};

use crate::catalog::{CatalogMode, CatalogStatus};
use crate::model::State;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PrismInstallState {
    Idle,
    Installing { phase: InstallPhase },
    Failed { message: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PrismInstallDone {
    Success {
        release: String,
        executable: String,
        merged: bool,
    },
    Failure {
        message: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PrismInstallEventKind {
    Phase(InstallPhase),
    Done(PrismInstallDone),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrismInstallEvent {
    pub attempt: u64,
    pub kind: PrismInstallEventKind,
}

#[derive(Default)]
pub struct PrismInstallInbox {
    pub events: Vec<PrismInstallEvent>,
}

pub struct PrismInstallUi {
    pub enabled: bool,
    pub auto_attempted: bool,
    pub attempt: u64,
    pub state: PrismInstallState,
    pub inbox: Arc<Mutex<PrismInstallInbox>>,
    pub waker: Option<Waker>,
}

impl Default for PrismInstallUi {
    fn default() -> Self {
        Self {
            enabled: true,
            auto_attempted: false,
            attempt: 0,
            state: PrismInstallState::Idle,
            inbox: Arc::new(Mutex::new(PrismInstallInbox::default())),
            waker: None,
        }
    }
}

impl PrismInstallUi {
    pub fn is_installing(&self) -> bool {
        matches!(self.state, PrismInstallState::Installing { .. })
    }

    pub fn progress_label(&self) -> Option<String> {
        match &self.state {
            PrismInstallState::Installing { phase } => Some(phase_label(phase)),
            PrismInstallState::Idle | PrismInstallState::Failed { .. } => None,
        }
    }
}

pub fn phase_label(phase: &InstallPhase) -> String {
    match phase {
        InstallPhase::CheckingRelease => {
            "Checking the latest Prism Launcher GitHub release…".into()
        }
        InstallPhase::Downloading {
            release,
            downloaded,
            total,
            ..
        } => {
            let mib = |bytes: u64| bytes as f64 / (1024.0 * 1024.0);
            match total {
                Some(total) if *total > 0 => {
                    let percent = ((*downloaded as f64 / *total as f64) * 100.0)
                        .floor()
                        .clamp(0.0, 100.0) as u32;
                    format!(
                        "Downloading Prism Launcher {release} · {:.1} / {:.1} MiB ({percent}%)",
                        mib(*downloaded),
                        mib(*total)
                    )
                }
                _ => format!(
                    "Downloading Prism Launcher {release} · {:.1} MiB",
                    mib(*downloaded)
                ),
            }
        }
        InstallPhase::Verifying { release } => {
            format!("Verifying Prism Launcher {release} SHA-256 checksum…")
        }
        InstallPhase::Extracting { release } => {
            format!("Extracting Prism Launcher {release} into PrismLauncher/…")
        }
    }
}

pub fn setup_prism_install(state: &mut State, waker: Waker) {
    state.catalog.install.waker = Some(waker);
}

pub fn poll_prism_install(s: &mut State, tx: &mut Tx) -> bool {
    if s.catalog.mode != CatalogMode::Live {
        return false;
    }
    let events: Vec<PrismInstallEvent> = match s.catalog.install.inbox.lock() {
        Ok(mut guard) => std::mem::take(&mut guard.events),
        Err(_) => return false,
    };
    if events.is_empty() {
        return false;
    }
    let mut changed = false;
    for event in events {
        if event.attempt != s.catalog.install.attempt {
            continue;
        }
        match event.kind {
            PrismInstallEventKind::Phase(phase) => {
                if s.catalog.install.is_installing() {
                    s.catalog.install.state = PrismInstallState::Installing { phase };
                    s.catalog.status = CatalogStatus::Installing;
                    changed = true;
                }
            }
            PrismInstallEventKind::Done(done) => {
                changed = true;
                match done {
                    PrismInstallDone::Success {
                        release,
                        executable,
                        merged,
                    } => {
                        s.catalog.install.state = PrismInstallState::Idle;
                        if merged {
                            s.log(format!(
                                "Prism Launcher {release} restored into existing PrismLauncher folder (existing files preserved; executable {executable})"
                            ));
                        } else {
                            s.log(format!(
                                "Prism Launcher {release} installed into {} (executable {executable})",
                                s.catalog.prism_dir.display()
                            ));
                        }
                        tx.announce(
                            format!("Prism Launcher {release} installed"),
                            LiveRegion::Polite,
                        );
                        s.catalog.status = CatalogStatus::Loading;
                        s.request_catalog_scan();
                    }
                    PrismInstallDone::Failure { message } => {
                        s.catalog.install.state = PrismInstallState::Failed {
                            message: message.clone(),
                        };
                        s.catalog.status = CatalogStatus::InstallFailed(message.clone());
                        s.log(format!("Prism Launcher install failed: {message}"));
                        tx.announce(
                            format!("Prism Launcher install failed: {message}"),
                            LiveRegion::Assertive,
                        );
                    }
                }
            }
        }
    }
    changed
}

impl State {
    /// Start the first automatic install attempt when the live scan finds no usable Prism
    /// executable. Subsequent failures stay visible with a manual Retry action.
    pub(crate) fn maybe_auto_install_prism(&mut self, needed: bool) -> bool {
        if self.catalog.mode != CatalogMode::Live
            || !self.catalog.install.enabled
            || self.catalog.install.auto_attempted
            || !needed
            || self.catalog.install.is_installing()
        {
            return false;
        }
        self.catalog.install.auto_attempted = true;
        let _ = self.spawn_prism_install_worker(true);
        true
    }

    pub fn start_prism_install_action(&mut self, tx: &mut Tx) {
        match self.catalog.mode {
            CatalogMode::Fixture | CatalogMode::Synthetic => {
                self.log(
                    "Prism Launcher installation is simulated in this preview scene; no network or file access",
                );
                tx.instant();
            }
            CatalogMode::Live => {
                if self.catalog.install.is_installing() {
                    self.log("Prism Launcher install is already in progress");
                    tx.instant();
                    return;
                }
                self.catalog.install.auto_attempted = true;
                match prism_install_needed(&self.catalog.root) {
                    Ok(false) => {
                        self.log("Prism Launcher is already installed; rescanning catalog");
                        self.request_catalog_scan();
                        tx.announce("Prism Launcher already installed", LiveRegion::Polite);
                        tx.instant();
                    }
                    Err(error) => {
                        let message = error.to_string();
                        self.catalog.install.state = PrismInstallState::Failed {
                            message: message.clone(),
                        };
                        self.catalog.status = CatalogStatus::InstallFailed(message.clone());
                        self.log(format!("Prism Launcher install failed: {message}"));
                        tx.announce(
                            format!("Prism Launcher install failed: {message}"),
                            LiveRegion::Assertive,
                        );
                        tx.instant();
                    }
                    Ok(true) => {
                        match self.spawn_prism_install_worker(false) {
                            Ok(()) => tx.announce(
                                "Installing Prism Launcher from GitHub",
                                LiveRegion::Polite,
                            ),
                            Err(message) => tx.announce(
                                format!("Prism Launcher install failed: {message}"),
                                LiveRegion::Assertive,
                            ),
                        }
                        tx.instant();
                    }
                }
            }
        }
    }

    fn spawn_prism_install_worker(&mut self, automatic: bool) -> Result<(), String> {
        self.catalog.install.attempt = self.catalog.install.attempt.wrapping_add(1).max(1);
        let attempt = self.catalog.install.attempt;
        let root = self.catalog.root.clone();
        let inbox = self.catalog.install.inbox.clone();
        let waker = self.catalog.install.waker.clone();
        self.catalog.install.state = PrismInstallState::Installing {
            phase: InstallPhase::CheckingRelease,
        };
        self.catalog.status = CatalogStatus::Installing;
        if automatic {
            self.log(format!(
                "Prism Launcher missing under {} — downloading latest stable release from GitHub",
                self.catalog.prism_dir.display()
            ));
        } else {
            self.log(format!(
                "Installing latest stable Prism Launcher from GitHub into {}",
                self.catalog.prism_dir.display()
            ));
        }
        let worker_inbox = inbox.clone();
        let worker_waker = waker.clone();
        let spawned = thread::Builder::new()
            .name("decksplit-prism-install".into())
            .spawn(move || {
                let mut progress = |phase: InstallPhase| {
                    if let Ok(mut guard) = worker_inbox.lock() {
                        guard.events.push(PrismInstallEvent {
                            attempt,
                            kind: PrismInstallEventKind::Phase(phase),
                        });
                    }
                    if let Some(waker) = &worker_waker {
                        waker();
                    }
                };
                let done = match install_latest_prism(&root, &mut progress) {
                    Ok(outcome) => PrismInstallDone::Success {
                        release: outcome.release,
                        executable: outcome.executable,
                        merged: outcome.merged,
                    },
                    Err(error) => PrismInstallDone::Failure {
                        message: error.to_string(),
                    },
                };
                if let Ok(mut guard) = inbox.lock() {
                    guard.events.push(PrismInstallEvent {
                        attempt,
                        kind: PrismInstallEventKind::Done(done),
                    });
                }
                if let Some(waker) = waker {
                    waker();
                }
            });
        if let Err(error) = spawned {
            let message = format!("Could not start Prism install worker: {error}");
            self.catalog.install.state = PrismInstallState::Failed {
                message: message.clone(),
            };
            self.catalog.status = CatalogStatus::InstallFailed(message.clone());
            self.log(format!("Prism Launcher install failed: {message}"));
            return Err(message);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::CatalogUi;
    use rune::Tx;
    use std::path::PathBuf;

    fn live_state(enabled: bool) -> State {
        let mut state = State {
            catalog: CatalogUi::live(
                PathBuf::from("/home/deck/DeckSplit/partydeck-minecraft"),
                "--root",
            ),
            ..State::default()
        };
        state.catalog.install.enabled = enabled;
        state.catalog.status = CatalogStatus::MissingRoot;
        state
    }

    #[test]
    fn disabled_automatic_install_never_starts_and_hides_manual_action() {
        let mut state = live_state(false);
        assert!(!state.maybe_auto_install_prism(true));
        assert!(!state.catalog.install.auto_attempted);
        assert_eq!(state.catalog.install_action_label(), None);

        let mut state = live_state(true);
        assert_eq!(state.catalog.install_action_label(), Some("Install Prism"));
        assert!(!state.maybe_auto_install_prism(false));
        assert!(!state.catalog.install.auto_attempted);
    }

    #[test]
    fn phase_events_update_download_progress_and_stale_attempts_are_ignored() {
        let mut state = live_state(true);
        state.catalog.install.attempt = 2;
        state.catalog.install.state = PrismInstallState::Installing {
            phase: InstallPhase::CheckingRelease,
        };
        state.catalog.status = CatalogStatus::Installing;
        let mut tx = Tx::default();
        {
            let mut inbox = state.catalog.install.inbox.lock().unwrap();
            inbox.events.push(PrismInstallEvent {
                attempt: 1,
                kind: PrismInstallEventKind::Phase(InstallPhase::Extracting {
                    release: "stale".into(),
                }),
            });
            inbox.events.push(PrismInstallEvent {
                attempt: 2,
                kind: PrismInstallEventKind::Phase(InstallPhase::Downloading {
                    release: "12.0.0".into(),
                    asset: "PrismLauncher-Linux-Qt6-Portable-12.0.0.tar.gz".into(),
                    downloaded: 25 * 1024 * 1024,
                    total: Some(50 * 1024 * 1024),
                }),
            });
        }
        assert!(poll_prism_install(&mut state, &mut tx));
        let label = state.catalog.install_progress_label().unwrap();
        assert!(
            label.contains("Downloading Prism Launcher 12.0.0"),
            "{label}"
        );
        assert!(label.contains("25.0 / 50.0 MiB (50%)"), "{label}");
        assert_eq!(state.catalog.status, CatalogStatus::Installing);
    }

    #[test]
    fn failure_event_sets_retryable_install_failure() {
        let mut state = live_state(true);
        state.catalog.install.attempt = 1;
        state.catalog.install.auto_attempted = true;
        state.catalog.install.state = PrismInstallState::Installing {
            phase: InstallPhase::Verifying {
                release: "12.0.0".into(),
            },
        };
        state
            .catalog
            .install
            .inbox
            .lock()
            .unwrap()
            .events
            .push(PrismInstallEvent {
                attempt: 1,
                kind: PrismInstallEventKind::Done(PrismInstallDone::Failure {
                    message: "downloaded archive SHA-256 mismatch".into(),
                }),
            });
        let mut tx = Tx::default();
        assert!(poll_prism_install(&mut state, &mut tx));
        assert_eq!(
            state.catalog.status,
            CatalogStatus::InstallFailed("downloaded archive SHA-256 mismatch".into())
        );
        assert_eq!(state.catalog.install_action_label(), Some("Retry install"));
        assert!(
            state
                .catalog
                .failing_blocker()
                .unwrap_or_default()
                .contains("Prism Launcher install failed")
        );
    }
}
