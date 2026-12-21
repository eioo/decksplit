use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use decksplit_core::geometry::LayoutChoice;
use decksplit_platform::DeviceClass;
use decksplit_runtime::plan::{DeviceNode, RuntimeConfig, RuntimeDevice, validate_plan};
use decksplit_runtime::session::{
    SessionRequest, SessionSlotSpec, build_session_plan, parse_bridge_events, read_bridge_events,
};
use decksplit_runtime::supervisor::{SessionSupervisor, StartOptions, StopTimings};

fn temp_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("decksplit-session-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_exec(path: &Path, content: &str) {
    fs::write(path, content).unwrap();
    let mut perms = fs::metadata(path).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(path, perms).unwrap();
}

struct Fixture {
    dir: PathBuf,
    root: PathBuf,
    backend: PathBuf,
    bridge_wrapper: PathBuf,
    devices: Vec<PathBuf>,
}

impl Fixture {
    fn new(name: &str, prism_script: &str) -> Self {
        let dir = temp_dir(name);
        let root = dir.join("root");
        let prism = root.join("PrismLauncher");
        fs::create_dir_all(prism.join("instances/foo/minecraft/mods")).unwrap();
        fs::create_dir_all(prism.join("libraries")).unwrap();
        fs::write(
            prism.join("accounts.json"),
            r#"{"formatVersion":3,"accounts":[{"profile":{"name":"Owner","id":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"},"type":"MSA","entitlement":{"ownsMinecraft":true},"active":true,"accessToken":"SECRET-TOKEN-MUST-NOT-APPEAR"}]}"#,
        )
        .unwrap();
        fs::write(
            prism.join("instances/foo/instance.cfg"),
            "[General]\nname=Fabulously Optimized\n",
        )
        .unwrap();
        fs::write(
            prism.join("instances/foo/mmc-pack.json"),
            r#"{"components":[{"uid":"net.minecraft","version":"1.21"}]}"#,
        )
        .unwrap();
        write_exec(&prism.join("PrismLauncher"), prism_script);
        let backend = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../backend")
            .canonicalize()
            .unwrap();
        let bridge_wrapper = dir.join("bridge-wrapper.py");
        fs::write(
            &bridge_wrapper,
            format!(
                "#!/usr/bin/env python3\nimport sys\nsys.path.insert(0, {backend:?})\nimport bridge, decksplit4 as v\nv.desktop_prism_closed = lambda root: None\nraise SystemExit(bridge.main(sys.argv[1:]))\n"
            ),
        )
        .unwrap();
        let device_a = dir.join("event-a.bin");
        let device_b = dir.join("event-b.bin");
        let device_hidden = dir.join("event-hidden.bin");
        fs::write(&device_a, [0u8; 24]).unwrap();
        fs::write(&device_b, [0u8; 24]).unwrap();
        fs::write(&device_hidden, [0u8; 24]).unwrap();
        Self {
            dir,
            root,
            backend,
            bridge_wrapper,
            devices: vec![device_a, device_b, device_hidden],
        }
    }

    fn devices(&self) -> Vec<RuntimeDevice> {
        [0, 1, 2]
            .iter()
            .map(|index| RuntimeDevice {
                class: DeviceClass::Gamepad,
                enabled: true,
                event: DeviceNode {
                    host_path: self.devices[*index].clone(),
                    sandbox_path: PathBuf::from(format!("/dev/input/event{}", 41 + index)),
                },
                js_siblings: Vec::new(),
                hidraw_paths: Vec::new(),
            })
            .collect()
    }

    fn request(&self, slots: Vec<SessionSlotSpec>, server: Option<String>) -> SessionRequest {
        SessionRequest {
            root: self.root.clone(),
            bridge_script: self.bridge_wrapper.clone(),
            python: PathBuf::from("python3"),
            base_id: "foo".into(),
            server,
            screen_width: 1280,
            screen_height: 800,
            layout: LayoutChoice::TopBottom,
            devices: self.devices(),
            slots,
            config: RuntimeConfig {
                use_gamescope: false,
                ..RuntimeConfig::default()
            },
        }
    }
}

fn fake_prism_script(root: &Path) -> String {
    format!(
        "#!/bin/sh\n\
original=\"$*\"\n\
offline=; dir=; launch=\n\
while [ $# -gt 0 ]; do case \"$1\" in --offline) offline=\"$2\"; shift 2;; --dir) dir=\"$2\"; shift 2;; --launch) launch=\"$2\"; shift 2;; *) shift;; esac; done\n\
printf '%s\\n' \"$original\" > \"{root}/invocation-$offline.txt\"\n\
ls /dev/input > \"{root}/devices-$offline.txt\"\n\
echo \"fake-prism-$offline\"\n\
exit 0\n",
        root = root.display()
    )
}

fn slot(player_id: &str, display: &str, alias: &str, device_index: usize) -> SessionSlotSpec {
    SessionSlotSpec {
        player_id: player_id.into(),
        display_name: display.into(),
        alias: alias.into(),
        device_index,
        account: None,
    }
}

#[test]
fn two_slots_launch_bridge_with_explicit_aliases_inside_isolated_slots() {
    if decksplit_runtime::find_executable(Path::new("bwrap")).is_none() {
        eprintln!("skipping: bwrap not available");
        return;
    }
    let dir = temp_dir("two-slots");
    let root = dir.join("root");
    let prism = root.join("PrismLauncher");
    fs::create_dir_all(prism.join("instances/foo/minecraft/mods")).unwrap();
    fs::create_dir_all(prism.join("libraries")).unwrap();
    fs::write(
        prism.join("accounts.json"),
        r#"{"formatVersion":3,"accounts":[{"profile":{"name":"Owner","id":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"},"type":"MSA","entitlement":{"ownsMinecraft":true},"active":true,"accessToken":"SECRET-TOKEN-MUST-NOT-APPEAR"}]}"#,
    )
    .unwrap();
    fs::write(
        prism.join("instances/foo/instance.cfg"),
        "[General]\nname=Fabulously Optimized\n",
    )
    .unwrap();
    fs::write(
        prism.join("instances/foo/mmc-pack.json"),
        r#"{"components":[{"uid":"net.minecraft","version":"1.21"}]}"#,
    )
    .unwrap();
    write_exec(&prism.join("PrismLauncher"), &fake_prism_script(&root));
    let backend = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../backend")
        .canonicalize()
        .unwrap();
    let bridge_wrapper = dir.join("bridge-wrapper.py");
    fs::write(
        &bridge_wrapper,
        format!(
            "#!/usr/bin/env python3\nimport sys\nsys.path.insert(0, {backend:?})\nimport bridge, decksplit4 as v\nv.desktop_prism_closed = lambda root: None\nraise SystemExit(bridge.main(sys.argv[1:]))\n"
        ),
    )
    .unwrap();
    let device_paths: Vec<PathBuf> = (0..3).map(|i| dir.join(format!("event-{i}.bin"))).collect();
    for path in &device_paths {
        fs::write(path, [0u8; 24]).unwrap();
    }
    let devices: Vec<RuntimeDevice> = device_paths
        .iter()
        .enumerate()
        .map(|(index, path)| RuntimeDevice {
            class: DeviceClass::Gamepad,
            enabled: true,
            event: DeviceNode {
                host_path: path.clone(),
                sandbox_path: PathBuf::from(format!("/dev/input/event{}", 41 + index)),
            },
            js_siblings: Vec::new(),
            hidraw_paths: Vec::new(),
        })
        .collect();
    let request = SessionRequest {
        root: root.clone(),
        bridge_script: bridge_wrapper,
        python: PathBuf::from("python3"),
        base_id: "foo".into(),
        server: Some("192.168.1.50:25565".into()),
        screen_width: 1280,
        screen_height: 800,
        layout: LayoutChoice::TopBottom,
        devices,
        slots: vec![
            slot("player-kalle", "Kalle", "Kalle", 0),
            slot("player-alina", "Alina", "Alina", 1),
        ],
        config: RuntimeConfig {
            use_gamescope: false,
            ..RuntimeConfig::default()
        },
    };
    let session = build_session_plan(&request).expect("valid session plan");
    assert_eq!(session.slots.len(), 2);
    assert_eq!(
        session.plan.display,
        decksplit_runtime::plan::DisplayBackend::DirectBwrap
    );
    let slot0_args = session.plan.slots[0].argv_strings();
    assert!(slot0_args.iter().any(|arg| arg == "launch-player"));
    assert!(
        slot0_args
            .windows(2)
            .any(|pair| pair == ["--player-alias", "Kalle"])
    );
    assert!(
        slot0_args
            .windows(2)
            .any(|pair| pair == ["--base-id", "foo"])
    );
    assert!(
        slot0_args
            .windows(2)
            .any(|pair| pair == ["--server", "192.168.1.50:25565"])
    );
    assert!(
        slot0_args
            .iter()
            .any(|arg| arg.ends_with("bridge-wrapper.py"))
    );
    validate_plan(&session.plan).expect("preflight valid");

    let log_dir = dir.join("logs");
    let mut supervisor =
        SessionSupervisor::start(session.plan.clone(), &log_dir, &StartOptions::default())
            .expect("supervisor start");
    let finished = supervisor
        .wait_all(Some(Duration::from_secs(30)))
        .expect("supervisor wait");
    assert!(finished, "session slots did not finish in time");
    let outcomes = supervisor.outcomes();
    assert_eq!(outcomes.len(), 2);
    for outcome in &outcomes {
        assert!(outcome.succeeded(), "slot failed: {outcome:?}");
        assert_eq!(outcome.exit_code, Some(0));
    }

    let log0 = fs::read_to_string(log_dir.join("slot-0.log")).unwrap();
    let log1 = fs::read_to_string(log_dir.join("slot-1.log")).unwrap();
    let events0 = parse_bridge_events(0, &log0);
    let events1 = parse_bridge_events(1, &log1);
    assert_eq!(read_bridge_events(0, &log_dir.join("slot-0.log")), events0);
    for (events, alias) in [(&events0, "Kalle"), (&events1, "Alina")] {
        let names: Vec<&str> = events.iter().map(|event| event.event.as_str()).collect();
        assert_eq!(names, ["prepared", "starting", "child_started", "exited"]);
        assert_eq!(events[0].payload["player_alias"], alias);
        assert_eq!(events[0].payload["controlify_detected"], false);
        assert!(
            events[0].payload["warnings"][0]
                .as_str()
                .unwrap()
                .contains("Controlify not detected")
        );
        assert_eq!(events[3].payload["exit_code"], 0);
    }
    assert!(log0.contains("fake-prism-Kalle"));
    assert!(log1.contains("fake-prism-Alina"));
    assert!(
        !log0.contains("Alina"),
        "slot 0 must only run Kalle: {log0}"
    );
    assert!(
        !log1.contains("Kalle"),
        "slot 1 must only run Alina: {log1}"
    );
    assert!(!log0.contains("SECRET-TOKEN-MUST-NOT-APPEAR"));
    assert!(!log1.contains("SECRET-TOKEN-MUST-NOT-APPEAR"));

    let inv_kalle = fs::read_to_string(root.join("invocation-Kalle.txt")).unwrap();
    let inv_alina = fs::read_to_string(root.join("invocation-Alina.txt")).unwrap();
    assert!(inv_kalle.contains("--offline Kalle"));
    assert!(inv_alina.contains("--offline Alina"));
    assert!(inv_kalle.contains("--profile Owner"));
    assert!(inv_kalle.contains("--server 192.168.1.50:25565"));
    let dir_kalle = inv_kalle
        .split_whitespace()
        .skip_while(|token| *token != "--dir")
        .nth(1)
        .unwrap();
    let dir_alina = inv_alina
        .split_whitespace()
        .skip_while(|token| *token != "--dir")
        .nth(1)
        .unwrap();
    assert_ne!(
        dir_kalle, dir_alina,
        "each player needs a private runtime dir"
    );

    let devices_kalle = fs::read_to_string(root.join("devices-Kalle.txt")).unwrap();
    let devices_alina = fs::read_to_string(root.join("devices-Alina.txt")).unwrap();
    assert_eq!(devices_kalle.trim(), "event41");
    assert_eq!(devices_alina.trim(), "event42");
    assert!(!devices_kalle.contains("event42") && !devices_kalle.contains("event43"));
    assert!(!devices_alina.contains("event41") && !devices_alina.contains("event43"));

    let state: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join("decksplit-v4.json")).unwrap()).unwrap();
    assert_eq!(state["schema"], 4);
    let players = state["packs"]["foo"]["players"].as_object().unwrap();
    assert_eq!(players.len(), 2);
    assert_ne!(players["Kalle"]["id"], players["Alina"]["id"]);
    assert!(!root.join("v4-handlers").exists());
    assert!(!root.join("PartyDeck").exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn session_plan_rejects_invalid_identity_server_device_and_layout() {
    let fixture = Fixture::new("validation", "#!/bin/sh\nexit 0\n");
    let good = || {
        fixture.request(
            vec![
                slot("p1", "Kalle", "Kalle", 0),
                slot("p2", "Alina", "Alina", 1),
            ],
            None,
        )
    };
    assert!(build_session_plan(&good()).is_ok());
    assert!(fixture.backend.join("bridge.py").is_file());

    let mut invalid = good();
    invalid.slots[0].alias = "ab".into();
    assert!(build_session_plan(&invalid).is_err());
    let mut invalid = good();
    invalid.slots[0].alias = "guest".into();
    assert!(build_session_plan(&invalid).is_err());
    let mut invalid = good();
    invalid.slots[1].alias = "kalle".into();
    assert!(build_session_plan(&invalid).is_err());
    let mut invalid = good();
    invalid.slots[1].account = Some("bad!".into());
    assert!(build_session_plan(&invalid).is_err());
    let mut invalid = good();
    invalid.server = Some("bad host".into());
    assert!(build_session_plan(&invalid).is_err());
    let mut invalid = good();
    invalid.server = Some("-evil:25565".into());
    assert!(build_session_plan(&invalid).is_err());
    let mut invalid = good();
    invalid.slots[1].device_index = 0;
    assert!(build_session_plan(&invalid).is_err());
    let mut invalid = good();
    invalid.slots[0].device_index = 9;
    assert!(build_session_plan(&invalid).is_err());
    let mut invalid = good();
    invalid.base_id = "../evil".into();
    assert!(build_session_plan(&invalid).is_err());
    let mut invalid = good();
    invalid.root = fixture.dir.join("missing-root");
    assert!(build_session_plan(&invalid).is_err());
    let mut invalid = good();
    invalid.bridge_script = fixture.dir.join("missing-bridge.py");
    assert!(build_session_plan(&invalid).is_err());
    let mut invalid = good();
    invalid.slots.truncate(2);
    invalid.layout = LayoutChoice::LeftRight; // valid for 2; use 3 slots to test unsupported explicit
    assert!(build_session_plan(&invalid).is_ok());
    let mut invalid = good();
    invalid.slots.truncate(2);
    invalid.slots.push(SessionSlotSpec {
        player_id: "p3".into(),
        display_name: "Mika".into(),
        alias: "Mika".into(),
        device_index: 2,
        account: None,
    });
    invalid.layout = LayoutChoice::TopBottom;
    assert!(build_session_plan(&invalid).is_err());
    invalid.layout = LayoutChoice::Automatic;
    assert!(build_session_plan(&invalid).is_ok());
    let _ = fs::remove_dir_all(&fixture.dir);
}

#[test]
fn session_cancel_stops_owned_slots_cleanly() {
    if decksplit_runtime::find_executable(Path::new("bwrap")).is_none() {
        eprintln!("skipping: bwrap not available");
        return;
    }
    let fixture = Fixture::new("cancel", "#!/bin/sh\nsleep 30\n");
    let request = fixture.request(vec![slot("player-kalle", "Kalle", "Kalle", 0)], None);
    let session = build_session_plan(&request).expect("valid plan");
    validate_plan(&session.plan).expect("valid preflight");
    let log_dir = fixture.dir.join("logs");
    let mut supervisor =
        SessionSupervisor::start(session.plan.clone(), &log_dir, &StartOptions::default())
            .expect("start");
    let finished = supervisor
        .wait_all(Some(Duration::from_millis(400)))
        .expect("poll");
    assert!(!finished, "fake long-running Prism should still be active");
    let outcomes = supervisor.stop_all(StopTimings {
        graceful: Duration::from_millis(300),
        kill: Duration::from_millis(800),
    });
    assert_eq!(outcomes.len(), 1);
    assert!(outcomes[0].stopped_by_request);
    assert!(outcomes[0].succeeded(), "{outcomes:?}");
    assert!(outcomes[0].error.is_none());
    let _ = fs::remove_dir_all(&fixture.dir);
}

#[test]
fn parse_bridge_events_ignores_unrelated_and_unsafe_lines() {
    let log = "fake child line\n{\"schema_version\":1,\"event\":\"prepared\",\"player_alias\":\"Kalle\",\"warnings\":[\"w\"],\"account_token\":\"SECRET\"}\n{\"schema_version\":2,\"event\":\"exited\"}\n{\"schema_version\":1,\"event\":\"unknown\"}\n{\"schema_version\":1,\"event\":\"exited\",\"exit_code\":3}\n";
    let events = parse_bridge_events(0, log);
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].event, "prepared");
    assert_eq!(events[0].payload["player_alias"], "Kalle");
    assert!(events[0].payload.get("account_token").is_none());
    assert_eq!(events[1].event, "exited");
    assert_eq!(events[1].payload["exit_code"], 3);
}
