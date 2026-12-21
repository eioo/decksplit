//! M5 session coordinator CLI: invoke explicit-player bridge slots and report structured events.
//!
//! This adapter uses the same `build_session_plan` and owned-group `SessionSupervisor` as the
//! native app. It exists for reproducible host smoke checks and manual hardware validation; the
//! explicit direct display backend is a local test mode, not a nested display.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use decksplit_core::geometry::LayoutChoice;
use decksplit_platform::DeviceClass;
use serde_json::json;

use crate::error::RuntimeError;
use crate::kwin::{kwin_kind_for_layout, start_kwin_script, stop_kwin_script};
use crate::plan::{DeviceNode, RuntimeConfig, RuntimeDevice, sanitized_summary, validate_plan};
use crate::session::{
    BridgeEvent, SessionRequest, SessionSlotSpec, build_session_plan, parse_bridge_events,
};
use crate::supervisor::{SessionSupervisor, StartOptions, StopTimings};

struct PlayerSpec {
    alias: String,
    host: PathBuf,
    sandbox: PathBuf,
}

struct Options {
    root: PathBuf,
    bridge: PathBuf,
    base_id: String,
    server: Option<String>,
    account: Option<String>,
    screen_width: u32,
    screen_height: u32,
    layout: LayoutChoice,
    players: Vec<PlayerSpec>,
    use_gamescope: bool,
    enable_kwin: bool,
    out: Option<PathBuf>,
    cancel_after_ms: u64,
    wait_ms: u64,
    grace_ms: u64,
    kill_ms: u64,
    spawn_delay_ms: u64,
    dry_run: bool,
}

fn usage() -> &'static str {
    "decksplit-session-cli --root PATH --base-id ID --player ALIAS=HOST[:SANDBOX] [OPTIONS]\n\
     --root PATH                  managed DeckSplit/Prism root\n\
     --base-id ID                 base modpack instance ID\n\
     --player ALIAS=HOST[:SANDBOX] explicit player alias + controller evdev host/sandbox path\n\
     --bridge PATH                bridge.py path (default backend/bridge.py)\n\
     --server HOST[:PORT]         optional server override (empty string forces manual LAN)\n\
     --account PROFILE            optional Prism profile name for every slot\n\
     --display NAME               gamescope | direct (default gamescope; direct is local test)\n\
     --screen WxH                 screen size (default 1280x800)\n\
     --layout NAME                top-bottom | left-right | automatic (default top-bottom)\n\
     --enable-kwin                load KWin split-screen script explicitly (off by default)\n\
     --out DIR                    logs/manifest directory\n\
     --cancel-after-ms N          stop owned slots after N ms (cancellation test)\n\
     --wait-ms N                  max wait before stop; 0 waits until all exit (default 0)\n\
     --spawn-delay-ms N           delay between slot starts (default 100)\n\
     --grace-ms N                 SIGTERM grace timeout (default 1500)\n\
     --kill-ms N                  SIGKILL timeout (default 1000)\n\
     --dry-run                    print sanitized plan and exit\n\
     --help"
}

fn parse_screen(raw: &str) -> Result<(u32, u32), String> {
    let (width, height) = raw
        .split_once('x')
        .ok_or_else(|| "--screen must be WxH".to_string())?;
    let width: u32 = width
        .parse()
        .map_err(|_| "--screen width must be an integer".to_string())?;
    let height: u32 = height
        .parse()
        .map_err(|_| "--screen height must be an integer".to_string())?;
    if width == 0 || height == 0 {
        return Err("--screen values must be non-zero".into());
    }
    Ok((width, height))
}

fn parse_layout(raw: &str) -> Result<LayoutChoice, String> {
    match raw {
        "top-bottom" | "horizontal" => Ok(LayoutChoice::TopBottom),
        "left-right" | "vertical" => Ok(LayoutChoice::LeftRight),
        "automatic" | "auto" => Ok(LayoutChoice::Automatic),
        other => Err(format!("unknown layout: {other}")),
    }
}

fn parse_player(raw: &str, next_event: &mut u32) -> Result<PlayerSpec, String> {
    let Some((alias, paths)) = raw.split_once('=') else {
        return Err("--player must be ALIAS=HOST[:SANDBOX]".into());
    };
    if alias.is_empty() {
        return Err("--player alias must not be empty".into());
    }
    let (host, sandbox) = match paths.split_once(':') {
        Some((host, sandbox)) if !sandbox.is_empty() => {
            (PathBuf::from(host), PathBuf::from(sandbox))
        }
        _ => {
            let sandbox = PathBuf::from(format!("/dev/input/event{}", *next_event));
            *next_event += 1;
            (PathBuf::from(paths), sandbox)
        }
    };
    if host.as_os_str().is_empty() || sandbox.as_os_str().is_empty() {
        return Err("--player host and sandbox paths must not be empty".into());
    }
    Ok(PlayerSpec {
        alias: alias.to_string(),
        host,
        sandbox,
    })
}

fn parse_args() -> Result<Options, String> {
    let mut options = Options {
        root: PathBuf::new(),
        bridge: PathBuf::from("backend/bridge.py"),
        base_id: String::new(),
        server: None,
        account: None,
        screen_width: 1280,
        screen_height: 800,
        layout: LayoutChoice::TopBottom,
        players: Vec::new(),
        use_gamescope: true,
        enable_kwin: false,
        out: None,
        cancel_after_ms: 0,
        wait_ms: 0,
        grace_ms: 1500,
        kill_ms: 1000,
        spawn_delay_ms: 100,
        dry_run: false,
    };
    let mut next_event = 41u32;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = |name: &str| {
            args.next()
                .ok_or_else(|| format!("missing value for {name}"))
        };
        match arg.as_str() {
            "--root" => options.root = PathBuf::from(value("--root")?),
            "--bridge" => options.bridge = PathBuf::from(value("--bridge")?),
            "--base-id" => options.base_id = value("--base-id")?,
            "--player" => options
                .players
                .push(parse_player(&value("--player")?, &mut next_event)?),
            "--server" => options.server = Some(value("--server")?),
            "--account" => options.account = Some(value("--account")?),
            "--display" => {
                let display = value("--display")?;
                if display != "gamescope" && display != "direct" {
                    return Err("--display must be gamescope or direct".into());
                }
                options.use_gamescope = display == "gamescope";
            }
            "--screen" => {
                let (width, height) = parse_screen(&value("--screen")?)?;
                options.screen_width = width;
                options.screen_height = height;
            }
            "--layout" => options.layout = parse_layout(&value("--layout")?)?,
            "--enable-kwin" => options.enable_kwin = true,
            "--out" => options.out = Some(PathBuf::from(value("--out")?)),
            "--cancel-after-ms" => {
                options.cancel_after_ms = value("--cancel-after-ms")?
                    .parse()
                    .map_err(|_| "--cancel-after-ms must be an integer".to_string())?;
            }
            "--wait-ms" => {
                options.wait_ms = value("--wait-ms")?
                    .parse()
                    .map_err(|_| "--wait-ms must be an integer".to_string())?;
            }
            "--grace-ms" => {
                options.grace_ms = value("--grace-ms")?
                    .parse()
                    .map_err(|_| "--grace-ms must be an integer".to_string())?;
            }
            "--kill-ms" => {
                options.kill_ms = value("--kill-ms")?
                    .parse()
                    .map_err(|_| "--kill-ms must be an integer".to_string())?;
            }
            "--spawn-delay-ms" => {
                options.spawn_delay_ms = value("--spawn-delay-ms")?
                    .parse()
                    .map_err(|_| "--spawn-delay-ms must be an integer".to_string())?;
            }
            "--dry-run" => options.dry_run = true,
            "--help" | "-h" => {
                println!("{}", usage());
                std::process::exit(0);
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    if options.root.as_os_str().is_empty() {
        return Err("--root is required".into());
    }
    if options.base_id.is_empty() {
        return Err("--base-id is required".into());
    }
    if options.players.is_empty() || options.players.len() > 4 {
        return Err("--player must be supplied 1 to 4 times".into());
    }
    Ok(options)
}

fn resolve_path(base: &Path, raw: &Path) -> PathBuf {
    if raw.is_absolute() {
        raw.to_path_buf()
    } else {
        base.join(raw)
    }
}

fn request_from_options(options: &Options, cwd: &Path) -> Result<SessionRequest, RuntimeError> {
    let mut devices = Vec::new();
    let mut slots = Vec::new();
    for (index, player) in options.players.iter().enumerate() {
        devices.push(RuntimeDevice {
            class: DeviceClass::Gamepad,
            enabled: true,
            event: DeviceNode {
                host_path: resolve_path(cwd, &player.host),
                sandbox_path: player.sandbox.clone(),
            },
            js_siblings: Vec::new(),
            hidraw_paths: Vec::new(),
        });
        slots.push(SessionSlotSpec {
            player_id: format!("player-{}", index),
            display_name: player.alias.clone(),
            alias: player.alias.clone(),
            device_index: index,
            account: options.account.clone(),
        });
    }
    Ok(SessionRequest {
        root: resolve_path(cwd, &options.root),
        bridge_script: resolve_path(cwd, &options.bridge),
        python: PathBuf::from("python3"),
        base_id: options.base_id.clone(),
        server: options.server.clone(),
        screen_width: options.screen_width,
        screen_height: options.screen_height,
        layout: options.layout,
        devices,
        slots,
        config: RuntimeConfig {
            use_gamescope: options.use_gamescope,
            ..RuntimeConfig::default()
        },
    })
}

fn event_json(event: BridgeEvent) -> serde_json::Value {
    json!({
        "slot_index": event.slot_index,
        "event": event.event,
        "payload": event.payload,
    })
}

struct ManifestInput<'a> {
    plan: &'a crate::plan::RuntimePlan,
    outcomes: &'a [crate::supervisor::SlotOutcome],
    events: &'a [BridgeEvent],
    cancelled: bool,
    timed_out: bool,
    kwin_error: Option<&'a str>,
}

fn write_manifest(
    out_dir: &Path,
    options: &Options,
    input: &ManifestInput<'_>,
) -> Result<(), RuntimeError> {
    let ManifestInput {
        plan,
        outcomes,
        events,
        cancelled,
        timed_out,
        kwin_error,
    } = *input;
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
            })
        })
        .collect();
    let manifest = json!({
        "schema_version": 1,
        "backend": match plan.display {
            crate::plan::DisplayBackend::Gamescope => "gamescope+bwrap",
            crate::plan::DisplayBackend::DirectBwrap => "direct-bwrap-test",
        },
        "screen": {"width": plan.screen_width, "height": plan.screen_height},
        "layout": format!("{:?}", plan.layout),
        "base_id": options.base_id,
        "slots": slot_manifest,
        "events": events.iter().cloned().map(event_json).collect::<Vec<_>>(),
        "summary": sanitized_summary(plan).lines().collect::<Vec<_>>(),
        "cancelled": cancelled,
        "timed_out": timed_out,
        "kwin_error": kwin_error,
    });
    fs::write(
        out_dir.join("manifest.json"),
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
    })
}

fn run() -> Result<u8, RuntimeError> {
    let options = parse_args().map_err(RuntimeError::Geometry)?;
    let cwd = std::env::current_dir().map_err(|error| RuntimeError::Io {
        context: "resolve current directory".into(),
        message: error.to_string(),
    })?;
    let request = request_from_options(&options, &cwd)?;
    let session = build_session_plan(&request)?;
    if options.dry_run {
        println!("{}", sanitized_summary(&session.plan));
        return Ok(0);
    }
    let out_dir = options
        .out
        .as_ref()
        .map(|path| resolve_path(&cwd, path))
        .unwrap_or_else(|| {
            cwd.join("artifacts/m5/session")
                .join(format!("run-{}", std::process::id()))
        });
    fs::create_dir_all(&out_dir).map_err(|error| RuntimeError::Io {
        context: "create output directory".into(),
        message: error.to_string(),
    })?;
    let out_dir = fs::canonicalize(&out_dir).map_err(|error| RuntimeError::Io {
        context: "canonicalize output directory".into(),
        message: error.to_string(),
    })?;
    validate_plan(&session.plan)?;
    println!("{}", sanitized_summary(&session.plan));

    let kwin_enabled = options.enable_kwin;
    if kwin_enabled {
        let kind = kwin_kind_for_layout(options.players.len(), options.layout);
        if let Err(error) = start_kwin_script(kind, &out_dir.join("kwin")) {
            let _ = stop_kwin_script();
            return Err(error);
        }
    }
    let logs_dir = out_dir.join("logs");
    let start_options = StartOptions {
        spawn_delay: Duration::from_millis(options.spawn_delay_ms),
    };
    let mut supervisor =
        match SessionSupervisor::start(session.plan.clone(), &logs_dir, &start_options) {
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

    let mut events = Vec::new();
    for slot in &session.plan.slots {
        let log_path = logs_dir.join(format!("slot-{}.log", slot.index));
        let text = fs::read_to_string(&log_path).unwrap_or_default();
        events.extend(parse_bridge_events(slot.index, &text));
    }
    write_manifest(
        &out_dir,
        &options,
        &ManifestInput {
            plan: &session.plan,
            outcomes: &outcomes,
            events: &events,
            cancelled,
            timed_out,
            kwin_error: kwin_error.as_deref(),
        },
    )?;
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
            eprintln!("decksplit-session-cli: {error}");
            ExitCode::from(2)
        }
    }
}
