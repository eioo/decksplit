//! M5 live Play/session UI state, request construction and launch/cancel actions.
//!
//! Only `CatalogMode::Live` launches real isolated slots. Fixture/synthetic scenes keep their
//! deterministic simulation. The worker emits only bridge schema-1 events with allowlisted
//! nonsecret fields; raw device paths, account tokens and launcher argv are never surfaced.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use decksplit_core::geometry::LayoutChoice;
use decksplit_platform::DeviceClass;
use decksplit_runtime::plan::DeviceNode;
use decksplit_runtime::{
    RuntimeConfig, RuntimeDevice, SessionRequest, SessionSlotSpec, build_session_plan,
};
use rune::{LiveRegion, Tx, Waker};

use crate::catalog::CatalogMode;
use crate::model::State;
use crate::session_events::set_live_failure;
use crate::session_worker::{SessionInbox, spawn_session_worker};

pub use crate::session_events::poll_session;

#[derive(Clone, Debug)]
pub struct SessionLaunchConfig {
    pub bridge_script: Option<PathBuf>,
    pub use_gamescope: bool,
    pub enable_kwin: bool,
    /// Default mode falls back to direct Bubblewrap windows when gamescope is not installed.
    /// Explicit `--runtime-display gamescope` keeps the strict missing-dependency error.
    pub allow_direct_fallback: bool,
    pub screen_width: u32,
    pub screen_height: u32,
}

impl Default for SessionLaunchConfig {
    fn default() -> Self {
        Self {
            bridge_script: None,
            use_gamescope: true,
            enable_kwin: true,
            allow_direct_fallback: true,
            screen_width: 1280,
            screen_height: 800,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectiveDisplay {
    pub use_gamescope: bool,
    pub enable_kwin: bool,
    pub fallback_warning: Option<String>,
}

pub fn resolve_effective_display(
    config: &SessionLaunchConfig,
    gamescope_available: bool,
) -> EffectiveDisplay {
    if !config.use_gamescope {
        return EffectiveDisplay {
            use_gamescope: false,
            enable_kwin: false,
            fallback_warning: None,
        };
    }
    if gamescope_available {
        return EffectiveDisplay {
            use_gamescope: true,
            enable_kwin: config.enable_kwin,
            fallback_warning: None,
        };
    }
    if config.allow_direct_fallback {
        return EffectiveDisplay {
            use_gamescope: false,
            enable_kwin: false,
            fallback_warning: Some(
                "Gamescope not found — falling back to direct Bubblewrap windows without KWin split-screen layout."
                    .into(),
            ),
        };
    }
    EffectiveDisplay {
        use_gamescope: true,
        enable_kwin: config.enable_kwin,
        fallback_warning: None,
    }
}

fn gamescope_available() -> bool {
    decksplit_runtime::find_executable(std::path::Path::new("gamescope")).is_some()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LiveSessionStage {
    Preparing,
    Launching,
    Running,
    Stopping,
    Failed { message: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveSessionPhase {
    pub stage: LiveSessionStage,
    pub slots: usize,
    pub layout: LayoutChoice,
    pub summary: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LiveSlotStatus {
    Preparing,
    Prepared,
    Starting,
    Running {
        pid: Option<u32>,
    },
    Exited {
        exit_code: Option<i32>,
        signal: Option<i32>,
    },
    Failed {
        message: String,
    },
}

impl LiveSlotStatus {
    pub fn label(&self) -> String {
        match self {
            Self::Preparing => "Preparing profile and instance…".into(),
            Self::Prepared => "Prepared — starting Prism".into(),
            Self::Starting => "Launching Prism…".into(),
            Self::Running { pid: Some(pid) } => format!("Running (pid {pid})"),
            Self::Running { pid: None } => "Running".into(),
            Self::Exited {
                exit_code: Some(0), ..
            } => "Exited cleanly".into(),
            Self::Exited { exit_code, signal } => {
                format!("Exited (code {exit_code:?}, signal {signal:?})")
            }
            Self::Failed { message } => format!("Failed: {message}"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveSlotUi {
    pub index: usize,
    pub player_id: String,
    pub display_name: String,
    pub alias: String,
    pub status: LiveSlotStatus,
    pub controlify: Option<bool>,
    pub warnings: Vec<String>,
}

pub struct LiveSessionUi {
    pub phase: Option<LiveSessionPhase>,
    pub slots: Vec<LiveSlotUi>,
    pub warnings: Vec<String>,
    pub log_dir: Option<PathBuf>,
    pub stop: Arc<AtomicBool>,
    pub inbox: Arc<Mutex<SessionInbox>>,
    pub waker: Option<Waker>,
}

impl Default for LiveSessionUi {
    fn default() -> Self {
        Self {
            phase: None,
            slots: Vec::new(),
            warnings: Vec::new(),
            log_dir: None,
            stop: Arc::new(AtomicBool::new(false)),
            inbox: Arc::new(Mutex::new(SessionInbox::default())),
            waker: None,
        }
    }
}

impl LiveSessionUi {
    pub fn is_active(&self) -> bool {
        self.phase.is_some()
    }
}

pub fn setup_session_runtime(state: &mut State, waker: Waker) {
    state.live_session.waker = Some(waker);
}

pub(crate) fn resolve_bridge_script(configured: Option<&PathBuf>) -> Option<PathBuf> {
    if let Some(path) = configured {
        return Some(path.clone());
    }
    if let Some(path) = std::env::var_os("DECKSPLIT_BRIDGE")
        .map(PathBuf::from)
        .filter(|path| !path.as_os_str().is_empty())
    {
        return Some(path);
    }
    let mut candidates = vec![PathBuf::from("backend/bridge.py")];
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidates.insert(0, dir.join("backend/bridge.py"));
        candidates.push(dir.join("../../backend/bridge.py"));
    }
    candidates.into_iter().find(|path| path.is_file())
}

#[cfg(test)]
fn build_session_request(state: &State) -> Result<SessionRequest, String> {
    let display = resolve_effective_display(&state.session_launch, gamescope_available());
    build_session_request_for_display(state, &display)
}

fn build_session_request_for_display(
    state: &State,
    display: &EffectiveDisplay,
) -> Result<SessionRequest, String> {
    if state.catalog.mode != CatalogMode::Live {
        return Err("Live session launch is only available in live mode.".into());
    }
    let base_id = state
        .lobby
        .selected_pack
        .clone()
        .ok_or_else(|| "Select a base Minecraft instance first.".to_string())?;
    let bridge_script = resolve_bridge_script(state.session_launch.bridge_script.as_ref())
        .ok_or_else(|| {
            "Maintained bridge script not found (backend/bridge.py); pass --bridge PATH or set DECKSPLIT_BRIDGE."
                .to_string()
        })?;
    let active_slots = state.lobby.active_slots();
    if active_slots.is_empty() {
        return Err("Assign at least one connected controller to play.".into());
    }
    let snapshot = &state.controllers.last_snapshot;
    let mut devices = Vec::with_capacity(active_slots.len());
    let mut slots = Vec::with_capacity(active_slots.len());
    for (index, active) in active_slots.iter().enumerate() {
        let controller = snapshot
            .controllers
            .iter()
            .find(|controller| {
                controller.live_id == active.controller_live_id
                    && !controller.virtual_device
                    && !controller.steam_input
            })
            .ok_or_else(|| {
                format!(
                    "Live controller device for {} is unavailable in the current snapshot.",
                    active.display_name
                )
            })?;
        devices.push(RuntimeDevice {
            class: DeviceClass::Gamepad,
            enabled: true,
            event: DeviceNode::same(&controller.event_path),
            js_siblings: controller.js_paths.iter().map(DeviceNode::same).collect(),
            hidraw_paths: controller
                .hidraw_paths
                .iter()
                .map(DeviceNode::same)
                .collect(),
        });
        slots.push(SessionSlotSpec {
            player_id: active.player_id.clone(),
            display_name: active.display_name.clone(),
            alias: active.alias.clone(),
            device_index: index,
            account: None,
        });
    }
    Ok(SessionRequest {
        root: state.catalog.root.clone(),
        bridge_script,
        python: PathBuf::from("python3"),
        base_id,
        server: Some(state.lobby.server.trim().to_string()),
        screen_width: state.session_launch.screen_width,
        screen_height: state.session_launch.screen_height,
        layout: state.lobby.layout,
        devices,
        slots,
        config: RuntimeConfig {
            use_gamescope: display.use_gamescope,
            ..RuntimeConfig::default()
        },
    })
}

impl State {
    pub fn play_live(&mut self, tx: &mut Tx) {
        if self.live_session.is_active() {
            return;
        }
        let validation = self.lobby.validate();
        self.lobby.last_validation = Some(validation.clone());
        if !validation.is_ready() {
            let first = validation
                .blockers
                .first()
                .cloned()
                .unwrap_or_else(|| "unknown blocker".into());
            self.log(format!(
                "Play blocked by {} validation blocker(s), {} warning(s): {first}",
                validation.blockers.len(),
                validation.warnings.len()
            ));
            tx.announce(format!("Play blocked: {first}"), LiveRegion::Assertive);
            return;
        }
        let display = resolve_effective_display(&self.session_launch, gamescope_available());
        let request = match build_session_request_for_display(self, &display) {
            Ok(request) => request,
            Err(message) => {
                self.live_session.phase = Some(LiveSessionPhase {
                    stage: LiveSessionStage::Failed {
                        message: message.clone(),
                    },
                    slots: 0,
                    layout: self.lobby.layout,
                    summary: String::new(),
                });
                self.log(format!("Play could not start — {message}"));
                tx.announce(format!("Session failed: {message}"), LiveRegion::Assertive);
                tx.focus_when_shown("session-return-lobby", true);
                tx.instant();
                return;
            }
        };
        let session = match build_session_plan(&request) {
            Ok(session) => session,
            Err(error) => {
                set_live_failure(self, error.to_string(), tx);
                return;
            }
        };
        let Some(waker) = self.live_session.waker.clone() else {
            set_live_failure(
                self,
                "Session worker is not initialized (runtime setup missing).".into(),
                tx,
            );
            return;
        };
        let log_dir = self.catalog.root.join("v4-logs").join("decksplit-session");
        if let Ok(mut inbox) = self.live_session.inbox.lock() {
            *inbox = SessionInbox::default();
        }
        self.live_session.stop.store(false, Ordering::Relaxed);
        self.live_session.warnings.clear();
        if let Some(warning) = &display.fallback_warning {
            self.live_session.warnings.push(warning.clone());
            self.log(format!("Display fallback — {warning}"));
        }
        self.live_session.log_dir = Some(log_dir.clone());
        self.live_session.slots = session
            .slots
            .iter()
            .map(|slot| LiveSlotUi {
                index: slot.index,
                player_id: slot.player_id.clone(),
                display_name: slot.display_name.clone(),
                alias: slot.alias.clone(),
                status: LiveSlotStatus::Preparing,
                controlify: None,
                warnings: Vec::new(),
            })
            .collect();
        let slots = session.slots.len();
        let layout = session.plan.layout;
        let summary = format!(
            "{slots} isolated slot(s) · {}×{}",
            request.screen_width, request.screen_height
        );
        self.live_session.phase = Some(LiveSessionPhase {
            stage: LiveSessionStage::Preparing,
            slots,
            layout,
            summary: summary.clone(),
        });
        self.log(format!(
            "Play requested — preparing {slots} isolated slot(s) for {}: {}",
            request.base_id,
            session
                .slots
                .iter()
                .map(|slot| slot.alias.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ));
        let enable_kwin = display.enable_kwin;
        let inbox = Arc::clone(&self.live_session.inbox);
        let stop = Arc::clone(&self.live_session.stop);
        let plan = session.plan;
        match spawn_session_worker(plan, log_dir, enable_kwin, inbox, stop, waker) {
            Ok(()) => {
                tx.announce("Preparing session", LiveRegion::Polite);
                tx.focus("stop-session", true);
                tx.instant();
            }
            Err(error) => {
                set_live_failure(self, format!("Cannot start session worker: {error}"), tx);
            }
        }
    }

    pub fn cancel_live_session(&mut self, tx: &mut Tx) {
        let Some(phase) = self.live_session.phase.as_ref() else {
            return;
        };
        match &phase.stage {
            LiveSessionStage::Failed { .. } => self.dismiss_live_failure(tx),
            LiveSessionStage::Stopping => {}
            _ => {
                let mut phase = phase.clone();
                phase.stage = LiveSessionStage::Stopping;
                self.live_session.phase = Some(phase);
                self.live_session.stop.store(true, Ordering::Relaxed);
                self.log("Stopping session — closing owned slots");
                tx.announce("Stopping session", LiveRegion::Polite);
                tx.instant();
            }
        }
    }

    pub fn dismiss_live_failure(&mut self, tx: &mut Tx) {
        if !matches!(
            self.live_session.phase.as_ref().map(|phase| &phase.stage),
            Some(LiveSessionStage::Failed { .. })
        ) {
            return;
        }
        self.live_session.phase = None;
        self.live_session.slots.clear();
        self.live_session.warnings.clear();
        self.live_session.log_dir = None;
        self.log("Session failure dismissed — returned to lobby");
        tx.focus_when_shown("play", true);
        tx.instant();
    }
}

#[cfg(test)]
#[path = "session_runtime_tests.rs"]
mod tests;
