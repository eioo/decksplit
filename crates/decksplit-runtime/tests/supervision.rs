use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use decksplit_core::geometry::LayoutChoice;
use decksplit_platform::DeviceClass;
use decksplit_runtime::plan::{
    DeviceNode, RuntimeConfig, RuntimeDevice, RuntimeError, RuntimeRequest, SlotRequest, build_plan,
};
use decksplit_runtime::supervisor::{SessionSupervisor, StartOptions, StopTimings};

fn temp_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("decksplit-sup-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn shell_slot(label: &str, script: &str, dir: &Path) -> SlotRequest {
    let mut slot = SlotRequest::new(label, "/bin/sh", dir);
    slot.args = vec!["-c".into(), script.into()];
    slot
}

fn direct_request(_dir: &Path, slots: Vec<SlotRequest>) -> RuntimeRequest {
    RuntimeRequest {
        screen_width: 1280,
        screen_height: 800,
        layout: LayoutChoice::TopBottom,
        devices: Vec::new(),
        slots,
        config: RuntimeConfig {
            use_gamescope: false,
            ..RuntimeConfig::default()
        },
    }
}

fn require_bwrap() -> bool {
    decksplit_runtime::find_executable(Path::new("bwrap")).is_some()
}

#[test]
fn one_failed_slot_is_reported_without_leaking_other_slot() {
    if !require_bwrap() {
        eprintln!("skipping: bwrap not available");
        return;
    }
    let dir = temp_dir("one-failed");
    let logs = dir.join("logs");
    let request = direct_request(
        &dir,
        vec![
            shell_slot("ok", "exit 0", &dir),
            shell_slot("bad", "exit 7", &dir),
        ],
    );
    let plan = build_plan(&request).unwrap();
    let mut supervisor = SessionSupervisor::start(plan, &logs, &StartOptions::default()).unwrap();
    assert!(supervisor.wait_all(Some(Duration::from_secs(5))).unwrap());
    let outcomes = supervisor.outcomes();
    assert_eq!(outcomes.len(), 2);
    assert_eq!(outcomes[0].exit_code, Some(0));
    assert!(outcomes[0].succeeded());
    assert_eq!(outcomes[1].exit_code, Some(7));
    assert!(!outcomes[1].succeeded());
    assert!(logs.join("slot-0.log").is_file());
    assert!(logs.join("slot-1.log").is_file());
    let session_log = fs::read_to_string(logs.join("session.log")).unwrap();
    assert!(session_log.contains("backend=direct-bwrap-test"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn timeout_stop_sends_sigterm_and_reaps_owned_groups() {
    if !require_bwrap() {
        eprintln!("skipping: bwrap not available");
        return;
    }
    let dir = temp_dir("timeout-stop");
    let logs = dir.join("logs");
    let mut slot0 = shell_slot("first", "sleep 30", &dir);
    slot0
        .env
        .push(("SESSION_TOKEN".into(), "never-log-this".into()));
    let request = direct_request(&dir, vec![slot0, shell_slot("second", "sleep 30", &dir)]);
    let plan = build_plan(&request).unwrap();
    let mut supervisor = SessionSupervisor::start(plan, &logs, &StartOptions::default()).unwrap();
    assert!(
        !supervisor
            .wait_all(Some(Duration::from_millis(120)))
            .unwrap()
    );
    let outcomes = supervisor.stop_all(StopTimings {
        graceful: Duration::from_millis(800),
        kill: Duration::from_millis(500),
    });
    assert_eq!(outcomes.len(), 2);
    for outcome in &outcomes {
        assert!(outcome.stopped_by_request, "{outcome:?}");
        assert!(outcome.error.is_none(), "{outcome:?}");
        assert!(outcome.succeeded(), "{outcome:?}");
    }
    let session_log = fs::read_to_string(logs.join("session.log")).unwrap();
    assert!(session_log.contains("SESSION_TOKEN"));
    assert!(!session_log.contains("never-log-this"));
    assert!(!session_log.contains("/bin/sh"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn forced_stop_after_grace_timeout_kills_stubborn_descendants() {
    if !require_bwrap() {
        eprintln!("skipping: bwrap not available");
        return;
    }
    let dir = temp_dir("forced-stop");
    let logs = dir.join("logs");
    let pidfile = dir.join("child.pid");
    let script = format!(
        "trap '' TERM; sleep 30 & echo $! > {}; wait",
        pidfile.display()
    );
    let request = direct_request(&dir, vec![shell_slot("stubborn", &script, &dir)]);
    let plan = build_plan(&request).unwrap();
    let mut supervisor = SessionSupervisor::start(plan, &logs, &StartOptions::default()).unwrap();
    let start = Instant::now();
    let child_pid = loop {
        if let Ok(raw) = fs::read_to_string(&pidfile) {
            if let Ok(pid) = raw.trim().parse::<i32>() {
                break pid;
            }
        }
        assert!(
            start.elapsed() < Duration::from_secs(3),
            "child pid not written"
        );
        std::thread::sleep(Duration::from_millis(15));
    };
    let stopped_at = Instant::now();
    let outcomes = supervisor.stop_all(StopTimings {
        graceful: Duration::from_millis(120),
        kill: Duration::from_millis(800),
    });
    assert!(stopped_at.elapsed() >= Duration::from_millis(100));
    assert_eq!(outcomes.len(), 1);
    assert!(outcomes[0].forced, "{:?}", outcomes[0]);
    assert!(outcomes[0].stopped_by_request);
    assert!(outcomes[0].error.is_none(), "{:?}", outcomes[0]);
    let deadline = Instant::now() + Duration::from_secs(1);
    loop {
        // SAFETY: signal 0 probes only the PID spawned inside this owned session.
        let alive = unsafe { libc::kill(child_pid, 0) } == 0;
        if !alive || Instant::now() >= deadline {
            assert!(!alive, "grandchild {child_pid} survived forced cleanup");
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn stop_all_does_not_kill_unrelated_process() {
    if !require_bwrap() {
        eprintln!("skipping: bwrap not available");
        return;
    }
    let dir = temp_dir("unrelated");
    let logs = dir.join("logs");
    let mut unrelated = Command::new("/bin/sh")
        .args(["-c", "sleep 30"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let request = direct_request(&dir, vec![shell_slot("owned", "sleep 30", &dir)]);
    let plan = build_plan(&request).unwrap();
    let mut supervisor = SessionSupervisor::start(plan, &logs, &StartOptions::default()).unwrap();
    assert!(
        !supervisor
            .wait_all(Some(Duration::from_millis(80)))
            .unwrap()
    );
    let _ = supervisor.stop_all(StopTimings {
        graceful: Duration::from_millis(500),
        kill: Duration::from_millis(500),
    });
    assert!(unrelated.try_wait().unwrap().is_none());
    let _ = unrelated.kill();
    let _ = unrelated.wait();
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn missing_bwrap_and_stale_device_fail_before_spawn() {
    let dir = temp_dir("preflight");
    let logs = dir.join("logs");
    let request = RuntimeRequest {
        screen_width: 1280,
        screen_height: 800,
        layout: LayoutChoice::TopBottom,
        devices: Vec::new(),
        slots: vec![shell_slot("slot", "exit 0", &dir)],
        config: RuntimeConfig {
            use_gamescope: false,
            bwrap: PathBuf::from("/definitely/missing/bwrap"),
            ..RuntimeConfig::default()
        },
    };
    let plan = build_plan(&request).unwrap();
    assert_eq!(
        SessionSupervisor::start(plan, &logs, &StartOptions::default())
            .err()
            .unwrap(),
        RuntimeError::MissingDependency {
            name: "/definitely/missing/bwrap".into()
        }
    );
    assert!(!logs.exists());

    let mut slot = shell_slot("slot", "exit 0", &dir);
    slot.devices = vec![0];
    let request = RuntimeRequest {
        screen_width: 1280,
        screen_height: 800,
        layout: LayoutChoice::TopBottom,
        devices: vec![RuntimeDevice {
            class: DeviceClass::Gamepad,
            enabled: true,
            event: DeviceNode::same("/definitely/missing/event9"),
            js_siblings: Vec::new(),
            hidraw_paths: Vec::new(),
        }],
        slots: vec![slot],
        config: RuntimeConfig {
            use_gamescope: false,
            bwrap: PathBuf::from("/bin/sh"),
            ..RuntimeConfig::default()
        },
    };
    let plan = build_plan(&request).unwrap();
    assert!(matches!(
        SessionSupervisor::start(plan, &logs, &StartOptions::default()),
        Err(RuntimeError::StaleDevicePath { .. })
    ));
    let _ = fs::remove_dir_all(&dir);
}
