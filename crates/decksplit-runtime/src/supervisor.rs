//! Owned slot process supervision: explicit process groups, graceful stop, forced group cleanup
//! and bounded reaping. Never signals by process name or kills unrelated processes.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use crate::error::RuntimeError;
use crate::plan::{RuntimePlan, sanitized_summary, validate_plan};
use crate::process::ManagedProcess;

pub use crate::process::StopTimings;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartOptions {
    pub spawn_delay: Duration,
}

impl Default for StartOptions {
    fn default() -> Self {
        Self {
            spawn_delay: Duration::from_millis(100),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlotOutcome {
    pub slot_index: usize,
    pub label: String,
    pub exit_code: Option<i32>,
    pub signal: Option<i32>,
    pub forced: bool,
    pub stopped_by_request: bool,
    pub error: Option<String>,
}

impl SlotOutcome {
    pub fn succeeded(&self) -> bool {
        if self.error.is_some() {
            return false;
        }
        if self.stopped_by_request {
            return true;
        }
        self.exit_code == Some(0)
    }
}

struct ManagedSlot {
    index: usize,
    label: String,
    process: Option<ManagedProcess>,
    outcome: Option<SlotOutcome>,
    exit_status: Option<ExitStatus>,
    stopped_by_request: bool,
    forced: bool,
    cleanup_sent: bool,
}

impl ManagedSlot {
    fn is_done(&self) -> bool {
        self.outcome.is_some()
    }

    fn finalize(&mut self) -> SlotOutcome {
        if let Some(outcome) = &self.outcome {
            return outcome.clone();
        }
        let status = self.exit_status;
        let outcome = SlotOutcome {
            slot_index: self.index,
            label: self.label.clone(),
            exit_code: status.and_then(|status| status.code()),
            signal: status.and_then(|status| status.signal()),
            forced: self.forced,
            stopped_by_request: self.stopped_by_request,
            error: None,
        };
        self.outcome = Some(outcome.clone());
        self.process = None;
        outcome
    }
}

pub struct SessionSupervisor {
    plan: RuntimePlan,
    log_dir: PathBuf,
    slots: Vec<ManagedSlot>,
}

impl SessionSupervisor {
    pub fn start(
        plan: RuntimePlan,
        log_dir: &Path,
        options: &StartOptions,
    ) -> Result<Self, RuntimeError> {
        validate_plan(&plan)?;
        fs::create_dir_all(log_dir).map_err(|error| RuntimeError::Io {
            context: "create runtime log directory".into(),
            message: error.to_string(),
        })?;
        let session_log_path = log_dir.join("session.log");
        let mut session_log =
            File::create(&session_log_path).map_err(|error| RuntimeError::Io {
                context: "create session log".into(),
                message: error.to_string(),
            })?;
        writeln!(session_log, "{}", sanitized_summary(&plan)).map_err(|error| {
            RuntimeError::Io {
                context: "write session log".into(),
                message: error.to_string(),
            }
        })?;

        let mut slots: Vec<ManagedSlot> = Vec::new();
        for slot in &plan.slots {
            let log_path = log_dir.join(format!("slot-{}.log", slot.index));
            let log = OpenOptions::new()
                .create(true)
                .truncate(true)
                .write(true)
                .open(&log_path)
                .map_err(|error| RuntimeError::Io {
                    context: format!("open log for slot {}", slot.index),
                    message: error.to_string(),
                })?;
            let err_log = log.try_clone().map_err(|error| RuntimeError::Io {
                context: format!("clone log for slot {}", slot.index),
                message: error.to_string(),
            })?;

            let mut command = Command::new(&slot.program);
            command
                .args(&slot.args)
                .envs(slot.env.iter().map(|(key, value)| (key, value)))
                .current_dir(&slot.cwd)
                .stdin(Stdio::null())
                .stdout(Stdio::from(log))
                .stderr(Stdio::from(err_log));

            match ManagedProcess::spawn(command) {
                Ok(process) => {
                    slots.push(ManagedSlot {
                        index: slot.index,
                        label: slot.label.clone(),
                        process: Some(process),
                        outcome: None,
                        exit_status: None,
                        stopped_by_request: false,
                        forced: false,
                        cleanup_sent: false,
                    });
                }
                Err(error) => {
                    let mut supervisor = Self {
                        plan: plan.clone(),
                        log_dir: log_dir.to_path_buf(),
                        slots,
                    };
                    let _ = supervisor.stop_all(StopTimings {
                        graceful: Duration::from_millis(200),
                        kill: Duration::from_millis(500),
                    });
                    return Err(RuntimeError::SpawnFailed {
                        slot: slot.index,
                        message: error.to_string(),
                    });
                }
            }

            if slot.index + 1 < plan.slots.len() && !options.spawn_delay.is_zero() {
                std::thread::sleep(options.spawn_delay);
            }
        }

        Ok(Self {
            plan,
            log_dir: log_dir.to_path_buf(),
            slots,
        })
    }

    pub fn plan(&self) -> &RuntimePlan {
        &self.plan
    }

    pub fn log_dir(&self) -> &Path {
        &self.log_dir
    }

    pub fn all_finished(&self) -> bool {
        self.slots.iter().all(ManagedSlot::is_done)
    }

    pub fn poll(&mut self) -> Result<(), RuntimeError> {
        for slot in &mut self.slots {
            if slot.is_done() {
                continue;
            }
            let Some(process) = &mut slot.process else {
                slot.finalize();
                continue;
            };
            if let Err(error) = process.try_reap() {
                slot.outcome = Some(SlotOutcome {
                    slot_index: slot.index,
                    label: slot.label.clone(),
                    exit_code: None,
                    signal: None,
                    forced: false,
                    stopped_by_request: false,
                    error: Some(error.to_string()),
                });
                continue;
            }
            if process.reaped.is_some() && slot.exit_status.is_none() {
                slot.exit_status = process.reaped;
            }
            if slot.exit_status.is_some() {
                if process.group_alive() {
                    if !slot.stopped_by_request && !slot.cleanup_sent {
                        // Direct bwrap exited while an owned descendant survived; force only this
                        // owned group rather than ever signalling by name.
                        process.signal_group(libc::SIGKILL).map_err(|error| {
                            RuntimeError::StopFailed {
                                slot: slot.index,
                                message: error.to_string(),
                            }
                        })?;
                        slot.cleanup_sent = true;
                        slot.forced = true;
                    }
                } else {
                    slot.finalize();
                }
            }
        }
        Ok(())
    }

    /// Wait until all slots finish or `timeout` elapses. Returns true when all finished.
    pub fn wait_all(&mut self, timeout: Option<Duration>) -> Result<bool, RuntimeError> {
        let deadline = timeout.map(|timeout| Instant::now() + timeout);
        loop {
            self.poll()?;
            if self.all_finished() {
                return Ok(true);
            }
            if deadline.is_some_and(|deadline| Instant::now() >= deadline) {
                return Ok(false);
            }
            std::thread::sleep(Duration::from_millis(15));
        }
    }

    /// Reap any already-exited children without blocking.
    pub fn drain(&mut self) -> Result<(), RuntimeError> {
        self.poll()
    }

    /// Stop all unfinished slots in reverse order. Sends SIGTERM to each owned process group,
    /// waits the grace period, then SIGKILLs only that owned group after timeout.
    pub fn stop_all(&mut self, timings: StopTimings) -> Vec<SlotOutcome> {
        let _ = self.poll();
        for slot in self.slots.iter_mut().rev() {
            if slot.is_done() {
                continue;
            }
            slot.stopped_by_request = true;
            let Some(process) = &mut slot.process else {
                slot.finalize();
                continue;
            };
            match process.stop(timings) {
                Ok((status, forced)) => {
                    if slot.exit_status.is_none() {
                        slot.exit_status = status;
                    }
                    if forced {
                        slot.forced = true;
                    }
                    slot.finalize();
                }
                Err(error) => {
                    slot.forced = true;
                    slot.outcome = Some(SlotOutcome {
                        slot_index: slot.index,
                        label: slot.label.clone(),
                        exit_code: slot.exit_status.and_then(|status| status.code()),
                        signal: slot.exit_status.and_then(|status| status.signal()),
                        forced: true,
                        stopped_by_request: true,
                        error: Some(error.to_string()),
                    });
                }
            }
        }
        self.outcomes()
    }

    pub fn outcomes(&self) -> Vec<SlotOutcome> {
        self.slots.iter().map(ManagedSlot::finalize_ref).collect()
    }
}

impl ManagedSlot {
    fn finalize_ref(&self) -> SlotOutcome {
        if let Some(outcome) = &self.outcome {
            return outcome.clone();
        }
        let status = self.exit_status;
        // During polling, outcomes are only needed for completed slots; synth a running marker
        // with no status when callers ask before stop/wait. CLI waits/stops before reading.
        SlotOutcome {
            slot_index: self.index,
            label: self.label.clone(),
            exit_code: status.and_then(|status| status.code()),
            signal: status.and_then(|status| status.signal()),
            forced: self.forced,
            stopped_by_request: self.stopped_by_request,
            error: if self.is_done() {
                None
            } else {
                Some("running".into())
            },
        }
    }
}

impl Drop for SessionSupervisor {
    fn drop(&mut self) {
        if !self.slots.iter().all(ManagedSlot::is_done) {
            let _ = self.stop_all(StopTimings {
                graceful: Duration::from_millis(200),
                kill: Duration::from_millis(500),
            });
        }
    }
}
