//! Background controller discovery/input worker and shared UI/inbox types.
//!
//! Fixture and synthetic scenes never start this worker. Live mode reads sysfs or a labeled
//! replay fixture in a background thread; input nodes are opened read-only and nonblocking.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use decksplit_core::PadButton;
use decksplit_core::controller_nav::ControllerNav;
use decksplit_platform::input::EventReader;
use decksplit_platform::{
    ControllerSnapshot, PadInputEvent, PlatformIssue, load_fixture, open_event_reader, scan_host,
};
use rune::Waker;

use crate::model::State;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ControllerSource {
    /// Deterministic scene state; no worker or device/file access.
    Fixture,
    /// Labeled discovery replay JSON, reloaded by the worker to simulate hotplug.
    Replay(PathBuf),
    /// Real Linux sysfs discovery and read-only evdev monitoring.
    Host,
}

impl ControllerSource {
    pub fn is_live(&self) -> bool {
        !matches!(self, Self::Fixture)
    }

    pub fn label(&self) -> String {
        match self {
            Self::Fixture => "Fixture controllers (simulated; no device access)".into(),
            Self::Replay(path) => format!("Replay fixture: {}", path.display()),
            Self::Host => "Linux sysfs + read-only evdev input".into(),
        }
    }
}

#[derive(Default)]
pub struct ControllerInbox {
    pub revision: u64,
    pub snapshot: Option<(u64, Result<ControllerSnapshot, String>)>,
    pub inputs: VecDeque<PadInputEvent>,
    pub notes: VecDeque<PlatformIssue>,
}

pub struct ControllersUi {
    pub source: ControllerSource,
    pub inbox: Arc<Mutex<ControllerInbox>>,
    pub stop: Arc<AtomicBool>,
    pub started: bool,
    pub applied_revision: u64,
    pub nav: ControllerNav,
    pub suppressed_buttons: BTreeSet<PadButton>,
    pub issues: Vec<PlatformIssue>,
    pub connected: usize,
    pub ignored_virtual: usize,
    pub ignored_names: Vec<String>,
    pub last_error: Option<String>,
    pub prefs_applied: bool,
    pub last_snapshot: ControllerSnapshot,
}

impl Default for ControllersUi {
    fn default() -> Self {
        Self::with_source(ControllerSource::Fixture)
    }
}

impl ControllersUi {
    pub fn with_source(source: ControllerSource) -> Self {
        Self {
            source,
            inbox: Arc::new(Mutex::new(ControllerInbox::default())),
            stop: Arc::new(AtomicBool::new(false)),
            started: false,
            applied_revision: 0,
            nav: ControllerNav::default(),
            suppressed_buttons: BTreeSet::new(),
            issues: Vec::new(),
            connected: 0,
            ignored_virtual: 0,
            ignored_names: Vec::new(),
            last_error: None,
            prefs_applied: false,
            last_snapshot: ControllerSnapshot::default(),
        }
    }

    pub fn live(&self) -> bool {
        self.source.is_live()
    }
}

impl Drop for ControllersUi {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

pub fn setup_controller_runtime(s: &mut State, waker: Waker) {
    if !s.controllers.live() || s.controllers.started {
        return;
    }
    s.controllers.started = true;
    let source = s.controllers.source.clone();
    let inbox = Arc::clone(&s.controllers.inbox);
    let stop = Arc::clone(&s.controllers.stop);
    let spawned = std::thread::Builder::new()
        .name("decksplit-controllers".into())
        .spawn(move || worker_loop(source, inbox, stop, waker));
    if let Err(error) = spawned {
        s.controllers.last_error = Some(format!("controller worker failed to start: {error}"));
        s.log(format!("Controller worker failed to start: {error}"));
    }
}

fn worker_loop(
    source: ControllerSource,
    inbox: Arc<Mutex<ControllerInbox>>,
    stop: Arc<AtomicBool>,
    waker: Waker,
) {
    let host = matches!(source, ControllerSource::Host);
    let sleep_for = if host {
        Duration::from_millis(18)
    } else {
        Duration::from_millis(80)
    };
    let mut last_result: Option<Result<ControllerSnapshot, String>> = None;
    let mut readers: BTreeMap<String, EventReader> = BTreeMap::new();
    let mut reported_open_failures: BTreeSet<String> = BTreeSet::new();
    let mut last_scan = Instant::now() - Duration::from_secs(1);
    while !stop.load(Ordering::Relaxed) {
        let now = Instant::now();
        if now.duration_since(last_scan) >= Duration::from_millis(200) {
            last_scan = now;
            let result = match &source {
                ControllerSource::Fixture => Ok(ControllerSnapshot::default()),
                ControllerSource::Replay(path) => load_fixture(path),
                ControllerSource::Host => Ok(scan_host()),
            };
            let changed = last_result.as_ref() != Some(&result);
            if changed {
                if host {
                    sync_readers(&result, &mut readers, &mut reported_open_failures, &inbox);
                }
                let mut wake = false;
                if let Ok(mut state) = inbox.lock() {
                    state.revision = state.revision.wrapping_add(1).max(1);
                    let revision = state.revision;
                    state.snapshot = Some((revision, result.clone()));
                    wake = true;
                }
                last_result = Some(result);
                if wake {
                    waker();
                }
            }
        }
        if host && !readers.is_empty() {
            let mut events = Vec::new();
            for reader in readers.values_mut() {
                match reader.read_events() {
                    Ok(read) => events.extend(read),
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {}
                    Err(error) => {
                        let note = PlatformIssue::new(
                            "input-read-error",
                            format!("Input read failed for {}: {error}", reader.live_id()),
                        );
                        if let Ok(mut state) = inbox.lock()
                            && !state.notes.contains(&note)
                        {
                            state.notes.push_back(note);
                        }
                    }
                }
            }
            if !events.is_empty() {
                if let Ok(mut state) = inbox.lock() {
                    for event in events {
                        if state.inputs.len() >= 256 {
                            state.inputs.pop_front();
                        }
                        state.inputs.push_back(event);
                    }
                }
                waker();
            }
        }
        std::thread::sleep(sleep_for);
    }
}

fn sync_readers(
    result: &Result<ControllerSnapshot, String>,
    readers: &mut BTreeMap<String, EventReader>,
    reported: &mut BTreeSet<String>,
    inbox: &Arc<Mutex<ControllerInbox>>,
) {
    let Ok(snapshot) = result else {
        return;
    };
    let desired: BTreeMap<String, String> = snapshot
        .controllers
        .iter()
        .filter(|controller| !controller.virtual_device && !controller.steam_input)
        .map(|controller| (controller.live_id.clone(), controller.event_path.clone()))
        .collect();
    readers.retain(|live_id, _| desired.contains_key(live_id));
    for (live_id, path) in desired {
        if readers.contains_key(&live_id) {
            continue;
        }
        match open_event_reader(std::path::Path::new(&path), &live_id) {
            Some(reader) => {
                readers.insert(live_id, reader);
            }
            None => {
                if reported.insert(live_id.clone()) {
                    let note = PlatformIssue::new(
                        "input-open-unavailable",
                        format!(
                            "Read-only input monitoring unavailable for {live_id}; discovery and capture of other controllers remain available"
                        ),
                    );
                    if let Ok(mut state) = inbox.lock() {
                        state.notes.push_back(note);
                    }
                }
            }
        }
    }
}
