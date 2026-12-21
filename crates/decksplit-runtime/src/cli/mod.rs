//! Runtime CLI adapter, independent of Rune.

mod options;
mod request;

use std::fs;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use crate::kwin::{kwin_kind_for_layout, start_kwin_script, stop_kwin_script};
use crate::plan::{DisplayBackend, RuntimeError, build_plan, sanitized_summary, validate_plan};
use crate::supervisor::{SessionSupervisor, StartOptions, StopTimings};
use options::parse_args;
use request::build_request;
use serde_json::json;

fn run() -> Result<u8, RuntimeError> {
    let options = parse_args().map_err(RuntimeError::Geometry)?;
    let cwd = std::env::current_dir().map_err(|error| RuntimeError::Io {
        context: "resolve current directory".into(),
        message: error.to_string(),
    })?;
    let out_dir = match &options.out {
        Some(path) if path.is_absolute() => path.clone(),
        Some(path) => cwd.join(path),
        None => cwd
            .join("artifacts/m4/runtime")
            .join(format!("run-{}", std::process::id())),
    };

    let request = build_request(&options, &out_dir).map_err(RuntimeError::Geometry)?;
    let plan = build_plan(&request)?;

    if options.dry_run {
        println!("{}", sanitized_summary(&plan));
        return Ok(0);
    }

    fs::create_dir_all(&out_dir).map_err(|error| RuntimeError::Io {
        context: "create output directory".into(),
        message: error.to_string(),
    })?;
    let out_dir = fs::canonicalize(&out_dir).map_err(|error| RuntimeError::Io {
        context: "canonicalize output directory".into(),
        message: error.to_string(),
    })?;

    // The plan was built with the pre-canonicalized path; rebuild only if paths differ so probe
    // reports land inside this directory consistently.
    let request = build_request(&options, &out_dir).map_err(RuntimeError::Geometry)?;
    let plan = build_plan(&request)?;
    validate_plan(&plan)?;
    println!("{}", sanitized_summary(&plan));

    let kwin_enabled = options.enable_kwin;
    if kwin_enabled {
        let kind = kwin_kind_for_layout(options.slots, options.layout);
        if let Err(error) = start_kwin_script(kind, &out_dir.join("kwin")) {
            let _ = stop_kwin_script();
            return Err(error);
        }
    }

    let logs_dir = out_dir.join("logs");
    let start_options = StartOptions {
        spawn_delay: Duration::from_millis(options.spawn_delay_ms),
    };
    let mut supervisor = match SessionSupervisor::start(plan.clone(), &logs_dir, &start_options) {
        Ok(supervisor) => supervisor,
        Err(error) => {
            if kwin_enabled {
                let _ = stop_kwin_script();
            }
            return Err(error);
        }
    };

    let started = Instant::now();
    let cancel_deadline = (options.cancel_after_ms > 0)
        .then(|| started + Duration::from_millis(options.cancel_after_ms));
    let wait_deadline =
        (options.wait_ms > 0).then(|| started + Duration::from_millis(options.wait_ms));
    let mut cancelled = false;
    let mut timed_out = false;
    loop {
        supervisor.poll()?;
        if supervisor.all_finished() {
            break;
        }
        if cancel_deadline.is_some_and(|deadline| Instant::now() >= deadline) {
            cancelled = true;
            break;
        }
        if wait_deadline.is_some_and(|deadline| Instant::now() >= deadline) {
            timed_out = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(15));
    }

    let outcomes = if supervisor.all_finished() {
        supervisor.outcomes()
    } else {
        supervisor.stop_all(StopTimings {
            graceful: Duration::from_millis(options.grace_ms),
            kill: Duration::from_millis(options.kill_ms),
        })
    };

    let mut kwin_error = None;
    if kwin_enabled && let Err(error) = stop_kwin_script() {
        kwin_error = Some(error.to_string());
    }

    let slot_manifest: Vec<_> = outcomes
        .iter()
        .map(|outcome| {
            json!({
                "slot_index": outcome.slot_index,
                "label": outcome.label,
                "exit_code": outcome.exit_code,
                "signal": outcome.signal,
                "forced": outcome.forced,
                "stopped_by_request": outcome.stopped_by_request,
                "error": outcome.error,
                "succeeded": outcome.succeeded(),
                "log": format!("logs/slot-{}.log", outcome.slot_index),
                "report": format!("slot-{}-report.json", outcome.slot_index),
            })
        })
        .collect();
    let manifest = json!({
        "schema_version": 1,
        "backend": match plan.display {
            DisplayBackend::Gamescope => "gamescope+bwrap",
            DisplayBackend::DirectBwrap => "direct-bwrap-test",
        },
        "screen": {"width": plan.screen_width, "height": plan.screen_height},
        "layout": format!("{:?}", plan.layout),
        "slots": slot_manifest,
        "summary": sanitized_summary(&plan).lines().collect::<Vec<_>>(),
        "cancelled": cancelled,
        "timed_out": timed_out,
        "kwin_error": kwin_error,
    });
    let manifest_path = out_dir.join("manifest.json");
    fs::write(
        &manifest_path,
        format!(
            "{}\n",
            serde_json::to_string_pretty(&manifest).map_err(|error| RuntimeError::Io {
                context: "serialize manifest".into(),
                message: error.to_string(),
            })?
        ),
    )
    .map_err(|error| RuntimeError::Io {
        context: "write manifest".into(),
        message: error.to_string(),
    })?;

    println!("out_dir={}", out_dir.display());
    for outcome in &outcomes {
        println!(
            "slot={} label={} succeeded={} exit_code={:?} signal={:?} forced={} stopped_by_request={}",
            outcome.slot_index,
            outcome.label,
            outcome.succeeded(),
            outcome.exit_code,
            outcome.signal,
            outcome.forced,
            outcome.stopped_by_request
        );
    }
    if cancelled {
        println!("cancelled=true");
    }
    if timed_out {
        println!("timed_out=true");
    }
    if let Some(error) = kwin_error {
        eprintln!("kwin stop failed: {error}");
        return Ok(1);
    }
    if outcomes.iter().all(|outcome| outcome.succeeded()) {
        Ok(0)
    } else {
        Ok(1)
    }
}

pub fn run_main() -> ExitCode {
    match run() {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("decksplit-runtime-cli: {error}");
            ExitCode::from(2)
        }
    }
}
