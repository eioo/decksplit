//! Owned slot process supervision: explicit process groups, graceful stop, forced group cleanup
//! and bounded reaping. Never signals by process name or kills unrelated processes.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use crate::plan::{RuntimeError, RuntimePlan, sanitized_summary, validate_plan};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StopTimings {
    pub graceful: Duration,
    pub kill: Duration,
}

impl Default for StopTimings {
    fn default() -> Self {
        Self {
            graceful: Duration::from_millis(1500),
            kill: Duration::from_millis(1000),
        }
    }
}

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

struct ManagedProcess {
    pgid: i32,
    child: Option<Child>,
    reaped: Option<ExitStatus>,
}

impl ManagedProcess {
    fn spawn(mut command: Command) -> std::io::Result<Self> {
        command.process_group(0);
        let child = command.spawn()?;
        let pgid = child.id() as i32;
        Ok(Self {
            pgid,
            child: Some(child),
            reaped: None,
        })
    }

    fn try_reap(&mut self) -> std::io::Result<Option<ExitStatus>> {
        if self.reaped.is_some() {
            return Ok(self.reaped);
        }
        if let Some(child) = &mut self.child {
            match child.try_wait()? {
                Some(status) => {
                    self.reaped = Some(status);
                    self.child = None;
                }
                None => {}
            }
        }
        Ok(self.reaped)
    }

    fn signal_group(&self, signal: i32) -> std::io::Result<()> {
        // SAFETY: `kill` with a negative PID targets only the process group we created for this
        // child via `process_group(0)`. The group id is never used after it has been observed gone.
        let result = unsafe { libc::kill(-self.pgid, signal) };
        if result == 0 {
            return Ok(());
        }
        let error = std::io::Error::last_os_error();
        if error.raw_os_error() == Some(libc::ESRCH) {
            Ok(())
        } else {
            Err(error)
        }
    }

    fn group_alive(&self) -> bool {
        // SAFETY: signal 0 probes only the owned process group; no state is changed.
        let result = unsafe { libc::kill(-self.pgid, 0) };
        if result == 0 {
            return true;
        }
        std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
    }

    fn stop(&mut self, timings: StopTimings) -> Result<(Option<ExitStatus>, bool), RuntimeError> {
        self.try_reap().map_err(|error| RuntimeError::StopFailed {
            slot: 0,
            message: error.to_string(),
        })?;
        if self.reaped.is_some() && !self.group_alive() {
            return Ok((self.reaped, false));
        }

        self.signal_group(libc::SIGTERM)
            .map_err(|error| RuntimeError::StopFailed {
                slot: 0,
                message: error.to_string(),
            })?;

        let graceful_deadline = Instant::now() + timings.graceful;
        loop {
            self.try_reap().map_err(|error| RuntimeError::StopFailed {
                slot: 0,
                message: error.to_string(),
            })?;
            if self.reaped.is_some() && !self.group_alive() {
                return Ok((self.reaped, false));
            }
            if Instant::now() >= graceful_deadline {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }

        self.signal_group(libc::SIGKILL)
            .map_err(|error| RuntimeError::StopFailed {
                slot: 0,
                message: error.to_string(),
            })?;
        let kill_deadline = Instant::now() + timings.kill;
        loop {
            self.try_reap().map_err(|error| RuntimeError::StopFailed {
                slot: 0,
                message: error.to_string(),
            })?;
            if self.reaped.is_some() && !self.group_alive() {
                return Ok((self.reaped, true));
            }
            if Instant::now() >= kill_deadline {
                return Err(RuntimeError::StopFailed {
                    slot: 0,
                    message: "owned process group still alive after SIGKILL".into(),
                });
            }
            std::thread::sleep(Duration::from_millis(10));
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn shell(script: &str) -> Command {
        let mut command = Command::new("/bin/sh");
        command.arg("-c").arg(script);
        command.stdin(Stdio::null());
        command.stdout(Stdio::null());
        command.stderr(Stdio::null());
        command
    }

    #[test]
    fn graceful_stop_reaps_owned_group() {
        let mut process = ManagedProcess::spawn(shell("sleep 30")).unwrap();
        let (status, forced) = process
            .stop(StopTimings {
                graceful: Duration::from_secs(1),
                kill: Duration::from_millis(500),
            })
            .unwrap();
        assert!(!forced);
        assert!(!process.group_alive());
        assert!(status.is_some());
    }

    #[test]
    fn forced_stop_kills_stubborn_group_after_timeout() {
        let dir = std::env::temp_dir().join(format!("decksplit-stop-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let pidfile = dir.join("child.pid");
        let script = format!(
            "trap '' TERM; sleep 30 & echo $! > {}; wait",
            pidfile.display()
        );
        let mut process = ManagedProcess::spawn(shell(&script)).unwrap();
        let start = Instant::now();
        let child_pid = loop {
            if let Ok(raw) = fs::read_to_string(&pidfile) {
                if let Ok(pid) = raw.trim().parse::<i32>() {
                    break pid;
                }
            }
            assert!(
                start.elapsed() < Duration::from_secs(2),
                "child pid not written"
            );
            std::thread::sleep(Duration::from_millis(10));
        };
        let started = Instant::now();
        let (_status, forced) = process
            .stop(StopTimings {
                graceful: Duration::from_millis(120),
                kill: Duration::from_millis(800),
            })
            .unwrap();
        assert!(forced);
        assert!(started.elapsed() >= Duration::from_millis(100));
        assert!(!process.group_alive());
        // Give init a moment to reap the orphaned grandchild if needed.
        let deadline = Instant::now() + Duration::from_secs(1);
        loop {
            // SAFETY: probe-only signal 0 for a PID we spawned in this test.
            let alive = unsafe { libc::kill(child_pid, 0) } == 0;
            if !alive || Instant::now() >= deadline {
                assert!(
                    !alive,
                    "grandchild {child_pid} survived owned-group cleanup"
                );
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn stopping_owned_group_does_not_kill_unrelated_process() {
        let mut unrelated = Command::new("/bin/sh")
            .args(["-c", "sleep 30"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut owned = ManagedProcess::spawn(shell("sleep 30")).unwrap();
        let _ = owned
            .stop(StopTimings {
                graceful: Duration::from_millis(100),
                kill: Duration::from_millis(500),
            })
            .unwrap();
        assert!(unrelated.try_wait().unwrap().is_none());
        let _ = unrelated.kill();
        let _ = unrelated.wait();
    }
}
