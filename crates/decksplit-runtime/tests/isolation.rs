use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use decksplit_core::geometry::LayoutChoice;
use decksplit_platform::DeviceClass;
use decksplit_runtime::plan::{
    DeviceNode, RuntimeConfig, RuntimeDevice, RuntimeRequest, SlotRequest, build_plan,
};
use decksplit_runtime::supervisor::{SessionSupervisor, StartOptions};
use serde_json::Value;

fn temp_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("decksplit-iso-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_button_event(path: &Path, code: u16, value: i32) {
    let mut buffer = [0u8; 24];
    buffer[16..18].copy_from_slice(&1u16.to_ne_bytes()); // EV_KEY
    buffer[18..20].copy_from_slice(&code.to_ne_bytes());
    buffer[20..24].copy_from_slice(&value.to_ne_bytes());
    fs::write(path, buffer).unwrap();
}

fn probe_slot(
    label: &str,
    index: usize,
    rect: (i32, i32, i32, i32),
    report: &Path,
    probe: &Path,
    cwd: &Path,
) -> SlotRequest {
    let mut slot = SlotRequest::new(label, probe, cwd);
    slot.devices = vec![index];
    slot.args = vec![
        "--slot-index".into(),
        index.to_string(),
        "--panel-width".into(),
        rect.2.to_string(),
        "--panel-height".into(),
        rect.3.to_string(),
        "--x".into(),
        rect.0.to_string(),
        "--y".into(),
        rect.1.to_string(),
        "--run-ms".into(),
        "40".into(),
        "--report".into(),
        report.to_string_lossy().into_owned(),
    ];
    slot
}

fn find_node<'a>(report: &'a Value, path: &str) -> Option<&'a Value> {
    report["input"]
        .as_array()?
        .iter()
        .find(|node| node["path"].as_str() == Some(path))
}

fn assert_runtime_inputs(report: &Value, expected_event: &str, unexpected_event: &str) {
    let event = find_node(report, expected_event).expect("assigned event node visible");
    assert_eq!(event["kind"], "event");
    assert_eq!(event["readable"], true);
    let signals = event["signals"].as_array().unwrap();
    assert!(
        !signals.is_empty(),
        "assigned controller event should decode: {report:#}"
    );
    assert!(find_node(report, unexpected_event).is_none());
    assert!(
        find_node(report, "/dev/input/event43").is_none(),
        "unassigned gamepad event must be absent"
    );
    let masked_hidraw = find_node(report, "/dev/input/hidraw9").expect("masked path listed");
    assert_eq!(masked_hidraw["readable"], false, "{masked_hidraw}");
    assert!(masked_hidraw["error"].is_string());
}

#[test]
fn two_direct_bwrap_probe_slots_isolate_devices_and_report_panels() {
    if decksplit_runtime::find_executable(Path::new("bwrap")).is_none() {
        eprintln!("skipping: bwrap not available");
        return;
    }
    let dir = temp_dir("library");
    let probe = PathBuf::from(env!("CARGO_BIN_EXE_decksplit-slot-probe"));
    let event_a = dir.join("event-a.bin");
    let event_b = dir.join("event-b.bin");
    let hidden = dir.join("event-hidden.bin");
    let hidraw_host = dir.join("hidraw-host.bin");
    write_button_event(&event_a, 0x130, 1); // BTN_SOUTH pressed
    write_button_event(&event_b, 0x131, 1); // BTN_EAST pressed
    write_button_event(&hidden, 0x134, 1); // BTN_WEST hidden
    fs::write(&hidraw_host, b"fake hidraw").unwrap();
    let js_a = dir.join("js-a");
    fs::write(&js_a, []).unwrap();

    let report_a = dir.join("slot-0-report.json");
    let report_b = dir.join("slot-1-report.json");
    let slots = vec![
        probe_slot("alpha", 0, (0, 0, 1280, 400), &report_a, &probe, &dir),
        probe_slot("beta", 1, (0, 400, 1280, 400), &report_b, &probe, &dir),
    ];
    let devices = vec![
        RuntimeDevice {
            class: DeviceClass::Gamepad,
            enabled: true,
            event: DeviceNode {
                host_path: event_a,
                sandbox_path: PathBuf::from("/dev/input/event41"),
            },
            js_siblings: vec![DeviceNode {
                host_path: js_a,
                sandbox_path: PathBuf::from("/dev/input/js5"),
            }],
            hidraw_paths: Vec::new(),
        },
        RuntimeDevice {
            class: DeviceClass::Gamepad,
            enabled: true,
            event: DeviceNode {
                host_path: event_b,
                sandbox_path: PathBuf::from("/dev/input/event42"),
            },
            js_siblings: Vec::new(),
            hidraw_paths: Vec::new(),
        },
        RuntimeDevice {
            class: DeviceClass::Gamepad,
            enabled: true,
            event: DeviceNode {
                host_path: hidden,
                sandbox_path: PathBuf::from("/dev/input/event43"),
            },
            js_siblings: Vec::new(),
            hidraw_paths: vec![DeviceNode {
                host_path: hidraw_host,
                sandbox_path: PathBuf::from("/dev/input/hidraw9"),
            }],
        },
    ];
    let mut request = RuntimeRequest {
        screen_width: 1280,
        screen_height: 800,
        layout: LayoutChoice::TopBottom,
        devices,
        slots,
        config: RuntimeConfig {
            use_gamescope: false,
            kbm_support: false,
            ..RuntimeConfig::default()
        },
    };
    // Only assign slots 0 and 1; slot 0 additionally exposes its js sibling via planner.
    request.slots[0]
        .env
        .push(("DECKSPLIT_SLOT_INDEX".into(), "0".into()));
    let plan = build_plan(&request).unwrap();
    let logs = dir.join("logs");
    let mut supervisor = SessionSupervisor::start(
        plan,
        &logs,
        &StartOptions {
            spawn_delay: Duration::from_millis(10),
        },
    )
    .unwrap();
    assert!(
        supervisor.wait_all(Some(Duration::from_secs(8))).unwrap(),
        "probe slots should finish"
    );
    let outcomes = supervisor.outcomes();
    assert_eq!(outcomes.len(), 2);
    for outcome in &outcomes {
        assert_eq!(outcome.exit_code, Some(0), "{outcome:?}");
        assert!(outcome.error.is_none(), "{outcome:?}");
    }

    let report_a: Value = serde_json::from_str(&fs::read_to_string(&report_a).unwrap()).unwrap();
    let report_b: Value = serde_json::from_str(&fs::read_to_string(&report_b).unwrap()).unwrap();
    assert_eq!(report_a["slot_index"], 0);
    assert_eq!(report_a["panel"]["width"], 1280);
    assert_eq!(report_a["panel"]["height"], 400);
    assert_eq!(report_a["panel"]["y"], 0);
    assert_eq!(report_b["slot_index"], 1);
    assert_eq!(report_b["panel"]["width"], 1280);
    assert_eq!(report_b["panel"]["height"], 400);
    assert_eq!(report_b["panel"]["y"], 400);
    assert!(
        report_a["display"]["width"].as_u64().unwrap_or(0) > 0,
        "display probe should report a display size"
    );
    assert_runtime_inputs(&report_a, "/dev/input/event41", "/dev/input/event42");
    assert_runtime_inputs(&report_b, "/dev/input/event42", "/dev/input/event41");
    assert!(find_node(&report_a, "/dev/input/js5").is_some());
    assert!(find_node(&report_b, "/dev/input/js5").is_none());
    assert_eq!(
        find_node(&report_a, "/dev/input/event41").unwrap()["signals"][0],
        "button:South:pressed"
    );
    assert_eq!(
        find_node(&report_b, "/dev/input/event42").unwrap()["signals"][0],
        "button:East:pressed"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cli_runs_two_isolated_slots_and_supports_cancellation() {
    if decksplit_runtime::find_executable(Path::new("bwrap")).is_none() {
        eprintln!("skipping: bwrap not available");
        return;
    }
    let dir = temp_dir("cli");
    let _probe = PathBuf::from(env!("CARGO_BIN_EXE_decksplit-slot-probe"));
    let cli = PathBuf::from(env!("CARGO_BIN_EXE_decksplit-runtime-cli"));
    let event_a = dir.join("event-a.bin");
    let event_b = dir.join("event-b.bin");
    write_button_event(&event_a, 0x130, 1);
    write_button_event(&event_b, 0x131, 1);
    let out = dir.join("run");
    let status = Command::new(&cli)
        .args([
            "--display",
            "direct",
            "--screen",
            "1280x800",
            "--layout",
            "top-bottom",
            "--slots",
            "2",
            "--device",
            &format!("0:gamepad:{}:/dev/input/event41", event_a.display()),
            "--device",
            &format!("1:gamepad:{}:/dev/input/event42", event_b.display()),
            "--mask-hidraw",
            "/dev/input/hidraw9",
            "--duration-ms",
            "40",
            "--spawn-delay-ms",
            "10",
            "--out",
            out.to_str().unwrap(),
            "--wait-ms",
            "4000",
        ])
        .output()
        .unwrap();
    assert!(
        status.status.success(),
        "cli failed: {}",
        String::from_utf8_lossy(&status.stderr)
    );
    let manifest: Value =
        serde_json::from_str(&fs::read_to_string(out.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(manifest["backend"], "direct-bwrap-test");
    assert_eq!(manifest["layout"], "TopBottom");
    assert_eq!(manifest["slots"][0]["succeeded"], true);
    assert_eq!(manifest["slots"][1]["succeeded"], true);
    let report_a: Value =
        serde_json::from_str(&fs::read_to_string(out.join("slot-0-report.json")).unwrap()).unwrap();
    let report_b: Value =
        serde_json::from_str(&fs::read_to_string(out.join("slot-1-report.json")).unwrap()).unwrap();
    assert_runtime_inputs(&report_a, "/dev/input/event41", "/dev/input/event42");
    assert_runtime_inputs(&report_b, "/dev/input/event42", "/dev/input/event41");

    let cancel_out = dir.join("cancel");
    let status = Command::new(&cli)
        .args([
            "--display",
            "direct",
            "--duration-ms",
            "5000",
            "--cancel-after-ms",
            "60",
            "--grace-ms",
            "500",
            "--out",
            cancel_out.to_str().unwrap(),
            "--wait-ms",
            "4000",
        ])
        .output()
        .unwrap();
    assert!(
        status.status.success(),
        "cancel cli failed: {}",
        String::from_utf8_lossy(&status.stderr)
    );
    let cancel_manifest: Value =
        serde_json::from_str(&fs::read_to_string(cancel_out.join("manifest.json")).unwrap())
            .unwrap();
    assert_eq!(cancel_manifest["cancelled"], true);
    assert_eq!(cancel_manifest["slots"][0]["stopped_by_request"], true);
    assert_eq!(cancel_manifest["slots"][1]["stopped_by_request"], true);
    let _ = fs::remove_dir_all(&dir);
}
