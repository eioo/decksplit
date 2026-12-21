//! Harmless per-slot test program for DeckSplit M4 runtime isolation checks.
//!
//! Reports configured panel geometry, actual X11 display size when discoverable, visible input
//! nodes and decoded gamepad-button events. It performs no grabs, permission changes, writes to
//! system paths or game launches; it only writes its optional report file and stdout.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use decksplit_platform::input::{PadAxis, PadButton, PadSignal, open_event_reader};
use serde::Serialize;

#[derive(Serialize)]
struct Report {
    schema_version: u32,
    slot_index: usize,
    pid: u32,
    panel: PanelReport,
    display: DisplayReport,
    input: Vec<InputNodeReport>,
}

#[derive(Serialize)]
struct PanelReport {
    width: Option<u32>,
    height: Option<u32>,
    x: Option<u32>,
    y: Option<u32>,
    source: String,
}

#[derive(Serialize)]
struct DisplayReport {
    detected: bool,
    width: Option<u32>,
    height: Option<u32>,
    source: String,
    detail: Option<String>,
}

#[derive(Serialize)]
struct InputNodeReport {
    path: String,
    kind: String,
    name: Option<String>,
    readable: bool,
    signals: Vec<String>,
    error: Option<String>,
}

struct Options {
    slot_index: usize,
    panel_width: Option<u32>,
    panel_height: Option<u32>,
    x: Option<u32>,
    y: Option<u32>,
    run_ms: u64,
    exit_code: i32,
    report: Option<PathBuf>,
}

fn parse_args() -> Result<Options, String> {
    let mut options = Options {
        slot_index: 0,
        panel_width: None,
        panel_height: None,
        x: None,
        y: None,
        run_ms: 100,
        exit_code: 0,
        report: None,
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let next = |args: &mut std::iter::Skip<std::env::Args>, name: &str| {
            args.next()
                .ok_or_else(|| format!("missing value for {name}"))
        };
        match arg.as_str() {
            "--slot-index" => {
                options.slot_index = next(&mut args, "--slot-index")?
                    .parse()
                    .map_err(|_| "--slot-index must be an integer".to_string())?;
            }
            "--panel-width" => {
                options.panel_width = Some(
                    next(&mut args, "--panel-width")?
                        .parse()
                        .map_err(|_| "--panel-width must be an integer".to_string())?,
                );
            }
            "--panel-height" => {
                options.panel_height = Some(
                    next(&mut args, "--panel-height")?
                        .parse()
                        .map_err(|_| "--panel-height must be an integer".to_string())?,
                );
            }
            "--x" => {
                options.x = Some(
                    next(&mut args, "--x")?
                        .parse()
                        .map_err(|_| "--x must be an integer".to_string())?,
                );
            }
            "--y" => {
                options.y = Some(
                    next(&mut args, "--y")?
                        .parse()
                        .map_err(|_| "--y must be an integer".to_string())?,
                );
            }
            "--run-ms" => {
                options.run_ms = next(&mut args, "--run-ms")?
                    .parse()
                    .map_err(|_| "--run-ms must be an integer".to_string())?;
            }
            "--exit-code" => {
                options.exit_code = next(&mut args, "--exit-code")?
                    .parse()
                    .map_err(|_| "--exit-code must be an integer".to_string())?;
            }
            "--report" => {
                options.report = Some(PathBuf::from(next(&mut args, "--report")?));
            }
            "--help" | "-h" => {
                println!(
                    "decksplit-slot-probe [--slot-index N] [--panel-width W --panel-height H --x X --y Y] [--run-ms N] [--exit-code N] [--report PATH]"
                );
                std::process::exit(0);
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    Ok(options)
}

fn env_u32(name: &str) -> Option<u32> {
    std::env::var(name).ok()?.parse().ok()
}

fn panel_report(options: &Options) -> PanelReport {
    let env_width = env_u32("DECKSPLIT_SLOT_WIDTH");
    let env_height = env_u32("DECKSPLIT_SLOT_HEIGHT");
    if options.panel_width.is_some() || options.panel_height.is_some() {
        PanelReport {
            width: options.panel_width,
            height: options.panel_height,
            x: options.x,
            y: options.y,
            source: "args".into(),
        }
    } else if env_width.is_some() || env_height.is_some() {
        PanelReport {
            width: env_width,
            height: env_height,
            x: env_u32("DECKSPLIT_SLOT_X"),
            y: env_u32("DECKSPLIT_SLOT_Y"),
            source: "env".into(),
        }
    } else {
        PanelReport {
            width: None,
            height: None,
            x: None,
            y: None,
            source: "missing".into(),
        }
    }
}

fn query_x11_dimensions() -> Option<(String, Option<(u32, u32)>)> {
    let display = std::env::var("DISPLAY").ok()?;
    let xdpyinfo = decksplit_runtime::find_executable(Path::new("xdpyinfo"));
    let Some(xdpyinfo) = xdpyinfo else {
        return Some((display, None));
    };
    let mut command =
        if let Some(timeout) = decksplit_runtime::find_executable(Path::new("timeout")) {
            let mut command = Command::new(timeout);
            command.arg("2").arg(xdpyinfo);
            command
        } else {
            Command::new(xdpyinfo)
        };
    let output = command.output().ok()?;
    if !output.status.success() {
        return Some((display, None));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    for line in text.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("dimensions:") else {
            continue;
        };
        let dims = rest.split_whitespace().next()?;
        let (width, height) = dims.split_once('x')?;
        if let (Ok(width), Ok(height)) = (width.parse(), height.parse()) {
            return Some((display, Some((width, height))));
        }
    }
    Some((display, None))
}

fn display_report(panel: &PanelReport) -> DisplayReport {
    match query_x11_dimensions() {
        Some((display, Some((width, height)))) => DisplayReport {
            detected: true,
            width: Some(width),
            height: Some(height),
            source: "xdpyinfo".into(),
            detail: Some(format!("DISPLAY={display}")),
        },
        Some((display, None)) => DisplayReport {
            detected: false,
            width: panel.width,
            height: panel.height,
            source: "panel-fallback".into(),
            detail: Some(format!(
                "xdpyinfo unavailable or failed for DISPLAY={display}"
            )),
        },
        None => DisplayReport {
            detected: false,
            width: panel.width,
            height: panel.height,
            source: "panel-fallback".into(),
            detail: Some("no DISPLAY".into()),
        },
    }
}

fn button_name(button: PadButton) -> &'static str {
    match button {
        PadButton::South => "South",
        PadButton::East => "East",
        PadButton::North => "North",
        PadButton::West => "West",
        PadButton::Start => "Start",
        PadButton::Select => "Select",
        PadButton::DpadUp => "DpadUp",
        PadButton::DpadDown => "DpadDown",
        PadButton::DpadLeft => "DpadLeft",
        PadButton::DpadRight => "DpadRight",
    }
}

fn axis_name(axis: PadAxis) -> &'static str {
    match axis {
        PadAxis::LeftX => "LeftX",
        PadAxis::LeftY => "LeftY",
    }
}

fn signal_string(signal: PadSignal) -> String {
    match signal {
        PadSignal::Button { button, pressed } => format!(
            "button:{}:{}",
            button_name(button),
            if pressed { "pressed" } else { "released" }
        ),
        PadSignal::Axis { axis, value } => format!("axis:{}:{value:.3}", axis_name(axis)),
    }
}

fn io_error_label(error: &std::io::Error) -> String {
    match error.kind() {
        std::io::ErrorKind::PermissionDenied => "permission-denied".into(),
        std::io::ErrorKind::NotFound => "not-found".into(),
        std::io::ErrorKind::WouldBlock => "would-block".into(),
        _ => "io-error".into(),
    }
}

fn friendly_name(name: &str) -> Option<String> {
    let path = Path::new("/sys/class/input").join(name).join("device/name");
    fs::read_to_string(path)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn inspect_input() -> Vec<InputNodeReport> {
    let mut paths: BTreeMap<String, PathBuf> = BTreeMap::new();
    if let Ok(entries) = fs::read_dir("/dev/input") {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            paths.insert(format!("/dev/input/{name}"), entry.path());
        }
    }
    if let Ok(entries) = fs::read_dir("/dev") {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with("hidraw") {
                paths.insert(format!("/dev/{name}"), entry.path());
            }
        }
    }

    let mut reports = Vec::new();
    for (display_path, path) in paths {
        let file_name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let kind = if file_name.starts_with("event") {
            "event"
        } else if file_name.starts_with("js") {
            "js"
        } else if file_name.starts_with("hidraw") {
            "hidraw"
        } else {
            "other"
        };
        let name = if kind == "event" {
            friendly_name(&file_name)
        } else {
            None
        };
        let mut signals = Vec::new();
        let (readable, error) = if kind == "event" {
            match open_event_reader(&path, &file_name) {
                Some(mut reader) => match reader.read_events() {
                    Ok(events) => {
                        signals.extend(events.into_iter().map(|event| signal_string(event.signal)));
                        (true, None)
                    }
                    Err(error) => (true, Some(io_error_label(&error))),
                },
                None => match File::open(&path) {
                    Ok(_) => (true, None),
                    Err(error) => (false, Some(io_error_label(&error))),
                },
            }
        } else {
            match File::open(&path) {
                Ok(_) => (true, None),
                Err(error) => (false, Some(io_error_label(&error))),
            }
        };
        reports.push(InputNodeReport {
            path: display_path,
            kind: kind.into(),
            name,
            readable,
            signals,
            error,
        });
    }
    reports
}

fn write_report(path: &Path, report: &Report) -> Result<(), String> {
    let json = serde_json::to_string_pretty(report)
        .map_err(|error| format!("serialize report: {error}"))?;
    fs::write(path, format!("{json}\n")).map_err(|error| format!("write report: {error}"))
}

fn main() {
    let options = match parse_args() {
        Ok(options) => options,
        Err(message) => {
            eprintln!("decksplit-slot-probe: {message}");
            std::process::exit(2);
        }
    };
    let panel = panel_report(&options);
    let display = display_report(&panel);
    let input = inspect_input();
    let report = Report {
        schema_version: 1,
        slot_index: options.slot_index,
        pid: std::process::id(),
        panel,
        display,
        input,
    };
    if let Some(path) = &options.report
        && let Err(error) = write_report(path, &report)
    {
        eprintln!("decksplit-slot-probe: {error}");
        std::process::exit(2);
    }
    match serde_json::to_string(&report) {
        Ok(json) => println!("{json}"),
        Err(error) => {
            eprintln!("decksplit-slot-probe: serialize stdout report: {error}");
            std::process::exit(2);
        }
    }
    if options.run_ms > 0 {
        std::thread::sleep(Duration::from_millis(options.run_ms));
    }
    std::process::exit(options.exit_code);
}
