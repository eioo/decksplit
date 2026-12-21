//! Owned process-group wrapper used by runtime supervision.

use std::os::unix::process::CommandExt;
use std::process::{Child, Command, ExitStatus};
use std::time::{Duration, Instant};

use crate::error::RuntimeError;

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

pub(crate) struct ManagedProcess {
    pgid: i32,
    child: Option<Child>,
    pub(crate) reaped: Option<ExitStatus>,
}

impl ManagedProcess {
    pub(crate) fn spawn(mut command: Command) -> std::io::Result<Self> {
        command.process_group(0);
        let child = command.spawn()?;
        let pgid = child.id() as i32;
        Ok(Self {
            pgid,
            child: Some(child),
            reaped: None,
        })
    }

    pub(crate) fn try_reap(&mut self) -> std::io::Result<Option<ExitStatus>> {
        if self.reaped.is_some() {
            return Ok(self.reaped);
        }
        if let Some(child) = &mut self.child
            && let Some(status) = child.try_wait()?
        {
            self.reaped = Some(status);
            self.child = None;
        }
        Ok(self.reaped)
    }

    pub(crate) fn signal_group(&self, signal: i32) -> std::io::Result<()> {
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

    pub(crate) fn group_alive(&self) -> bool {
        // SAFETY: signal 0 probes only the owned process group; no state is changed.
        let result = unsafe { libc::kill(-self.pgid, 0) };
        if result == 0 {
            return true;
        }
        std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
    }

    pub(crate) fn stop(
        &mut self,
        timings: StopTimings,
    ) -> Result<(Option<ExitStatus>, bool), RuntimeError> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::process::Stdio;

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
            if let Ok(raw) = fs::read_to_string(&pidfile)
                && let Ok(pid) = raw.trim().parse::<i32>()
            {
                break pid;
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
