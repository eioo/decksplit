//! Background M5 session worker: validate the runtime plan, start owned Bridgewrap slots and
//! stream only allowlisted schema-1 bridge events back to the UI. Cancellation stops only the
//! process groups this session spawned.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use decksplit_runtime::{
    BridgeEvent, RuntimePlan, SessionSupervisor, SlotOutcome, StartOptions, StopTimings,
    kwin_kind_for_layout, parse_bridge_events, start_kwin_script, stop_kwin_script, validate_plan,
};
use rune::Waker;

#[derive(Default)]
pub struct SessionInbox {
    pub events: Vec<BridgeEvent>,
    pub done: Option<SessionDone>,
}

#[derive(Clone, Debug)]
pub struct SessionDone {
    pub cancelled: bool,
    pub outcomes: Vec<SlotOutcome>,
    pub error: Option<String>,
    pub kwin_error: Option<String>,
    pub log_dir: PathBuf,
}

#[derive(Clone, Default)]
struct LogCursor {
    offset: u64,
    partial: String,
}

pub fn spawn_session_worker(
    plan: RuntimePlan,
    log_dir: PathBuf,
    enable_kwin: bool,
    inbox: Arc<Mutex<SessionInbox>>,
    stop: Arc<AtomicBool>,
    waker: Waker,
) -> std::io::Result<()> {
    thread::Builder::new()
        .name("decksplit-session".into())
        .spawn(move || {
            let done = run_session(plan, log_dir, enable_kwin, &inbox, &stop, &waker);
            if let Ok(mut guard) = inbox.lock() {
                guard.done = Some(done);
            }
            waker();
        })?;
    Ok(())
}

fn done_with_error(
    log_dir: PathBuf,
    cancelled: bool,
    error: String,
    kwin_error: Option<String>,
) -> SessionDone {
    SessionDone {
        cancelled,
        outcomes: Vec::new(),
        error: Some(error),
        kwin_error,
        log_dir,
    }
}

fn run_session(
    plan: RuntimePlan,
    log_dir: PathBuf,
    enable_kwin: bool,
    inbox: &Arc<Mutex<SessionInbox>>,
    stop: &Arc<AtomicBool>,
    waker: &Waker,
) -> SessionDone {
    if stop.load(Ordering::Relaxed) {
        return done_with_error(log_dir, true, String::new(), None);
    }
    if let Err(error) = validate_plan(&plan) {
        return done_with_error(log_dir, false, error.to_string(), None);
    }
    let mut kwin_started = false;
    if enable_kwin {
        let kind = kwin_kind_for_layout(plan.slots.len(), plan.layout);
        match start_kwin_script(kind, &log_dir.join("kwin")) {
            Ok(()) => kwin_started = true,
            Err(error) => {
                return done_with_error(
                    log_dir,
                    false,
                    format!("KWin startup failed: {error}"),
                    None,
                );
            }
        }
    }
    let mut supervisor =
        match SessionSupervisor::start(plan.clone(), &log_dir, &StartOptions::default()) {
            Ok(supervisor) => supervisor,
            Err(error) => {
                let mut kwin_error = None;
                if kwin_started && let Err(stop_error) = stop_kwin_script() {
                    kwin_error = Some(stop_error.to_string());
                }
                return done_with_error(log_dir, false, error.to_string(), kwin_error);
            }
        };

    let mut cursors = vec![LogCursor::default(); plan.slots.len()];
    let mut cancelled = false;
    let mut poll_error = None;
    loop {
        if let Err(error) = supervisor.poll() {
            poll_error = Some(error.to_string());
            break;
        }
        drain_events(&plan, &log_dir, &mut cursors, inbox, waker);
        if supervisor.all_finished() {
            break;
        }
        if stop.load(Ordering::Relaxed) {
            cancelled = true;
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }

    let outcomes = if cancelled || poll_error.is_some() {
        let outcomes = supervisor.stop_all(StopTimings::default());
        drain_events(&plan, &log_dir, &mut cursors, inbox, waker);
        outcomes
    } else {
        supervisor.outcomes()
    };
    let mut kwin_error = None;
    if kwin_started && let Err(error) = stop_kwin_script() {
        kwin_error = Some(error.to_string());
    }
    SessionDone {
        cancelled,
        outcomes,
        error: poll_error,
        kwin_error,
        log_dir,
    }
}

fn drain_events(
    plan: &RuntimePlan,
    log_dir: &Path,
    cursors: &mut [LogCursor],
    inbox: &Arc<Mutex<SessionInbox>>,
    waker: &Waker,
) {
    let mut new_events = Vec::new();
    for (position, slot) in plan.slots.iter().enumerate() {
        let path = log_dir.join(format!("slot-{}.log", slot.index));
        let Ok(mut file) = File::open(path) else {
            continue;
        };
        let cursor = &mut cursors[position];
        let length = file.metadata().map(|meta| meta.len()).unwrap_or(0);
        if length <= cursor.offset {
            continue;
        }
        if file.seek(SeekFrom::Start(cursor.offset)).is_err() {
            continue;
        }
        let mut bytes = Vec::new();
        if file.read_to_end(&mut bytes).is_err() {
            continue;
        }
        cursor.offset += bytes.len() as u64;
        cursor.partial.push_str(&String::from_utf8_lossy(&bytes));
        while let Some(index) = cursor.partial.find('\n') {
            let line: String = cursor.partial[..index].to_string();
            cursor.partial.drain(..=index);
            new_events.extend(parse_bridge_events(slot.index, &line));
        }
    }
    if new_events.is_empty() {
        return;
    }
    if let Ok(mut guard) = inbox.lock() {
        guard.events.extend(new_events);
    }
    waker();
}
