use super::*;
use crate::controller_runtime::ControllerSource;
use std::fs;
use std::path::Path;

use decksplit_core::{BasePack, ControllerBinding};
use decksplit_platform::{ControllerSnapshot, IdentityEvidence, PlatformController};
use decksplit_runtime::parse_bridge_events;
use rune::Tx;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("decksplit-session-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn controller(index: usize, path: &Path, js: &Path, hidraw: &Path, fp: char) -> PlatformController {
    PlatformController {
        live_id: format!("event{index}"),
        event_path: path.to_string_lossy().into_owned(),
        name: format!("Controller {index}"),
        bus: 3,
        vendor: 1,
        product: 2,
        version: 3,
        identity: Some(IdentityEvidence {
            kind: "serial".into(),
            fingerprint: fp.to_string().repeat(64),
            label: "Unique serial".into(),
            confidence: 100,
        }),
        model_hint: "model".into(),
        steam_input: false,
        virtual_device: false,
        interfaces: Vec::new(),
        hidraw_paths: vec![hidraw.to_string_lossy().into_owned()],
        js_paths: vec![js.to_string_lossy().into_owned()],
    }
}

fn live_state_with_devices(dir: &Path) -> State {
    let root = dir.join("root");
    fs::create_dir_all(&root).unwrap();
    let backend = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../backend/bridge.py")
        .canonicalize()
        .unwrap();
    let mut state = State::live(
        root,
        "--root",
        ControllerSource::Host,
        SessionLaunchConfig {
            bridge_script: Some(backend),
            use_gamescope: false,
            enable_kwin: false,
            allow_direct_fallback: true,
            screen_width: 1280,
            screen_height: 800,
        },
        false,
    );
    state.catalog.status = crate::catalog::CatalogStatus::Ready;
    state.lobby.packs = vec![BasePack {
        id: "foo".into(),
        name: "Foo Pack".into(),
        minecraft: "1.21".into(),
        loader: "Fabric".into(),
        controlify: Some(false),
        started: true,
    }];
    state.lobby.selected_pack = Some("foo".into());
    state.lobby.layout = LayoutChoice::TopBottom;
    state.lobby.server = "192.168.1.50:25565".into();
    let event_a = dir.join("event-a.bin");
    let event_b = dir.join("event-b.bin");
    let js_a = dir.join("js-a.bin");
    let hidraw_a = dir.join("hidraw-a.bin");
    for path in [&event_a, &event_b, &js_a, &hidraw_a] {
        fs::write(path, [0u8; 24]).unwrap();
    }
    let fp_a = "a".repeat(64);
    let fp_b = "b".repeat(64);
    state.lobby.bindings = vec![
        ControllerBinding {
            key: format!("serial:{fp_a}"),
            player_id: "player-kalle".into(),
            persistent: true,
            label: "Controller 0".into(),
        },
        ControllerBinding {
            key: format!("serial:{fp_b}"),
            player_id: "player-alina".into(),
            persistent: true,
            label: "Controller 1".into(),
        },
    ];
    state.apply_controller_snapshot(ControllerSnapshot {
        controllers: vec![
            controller(0, &event_a, &js_a, &hidraw_a, 'a'),
            controller(1, &event_b, &js_a, &hidraw_a, 'b'),
        ],
        issues: Vec::new(),
    });
    state
}

#[test]
fn gamescope_fallback_only_applies_to_auto_default_not_explicit_gamescope() {
    let auto = SessionLaunchConfig::default();
    let fallback = resolve_effective_display(&auto, false);
    assert!(!fallback.use_gamescope);
    assert!(!fallback.enable_kwin);
    assert!(
        fallback
            .fallback_warning
            .as_deref()
            .is_some_and(|warning| warning.contains("Gamescope not found"))
    );
    let available = resolve_effective_display(&auto, true);
    assert!(available.use_gamescope);
    assert!(available.enable_kwin);
    assert!(available.fallback_warning.is_none());

    let explicit = SessionLaunchConfig {
        allow_direct_fallback: false,
        ..SessionLaunchConfig::default()
    };
    let strict = resolve_effective_display(&explicit, false);
    assert!(strict.use_gamescope);
    assert!(strict.enable_kwin);
    assert!(strict.fallback_warning.is_none());

    let direct = SessionLaunchConfig {
        use_gamescope: false,
        allow_direct_fallback: true,
        ..SessionLaunchConfig::default()
    };
    let direct_display = resolve_effective_display(&direct, true);
    assert!(!direct_display.use_gamescope);
    assert!(!direct_display.enable_kwin);
    assert!(direct_display.fallback_warning.is_none());
}

#[test]
fn live_request_uses_direct_bwrap_when_gamescope_fallback_is_selected() {
    let dir = temp_dir("fallback-request");
    let mut state = live_state_with_devices(&dir);
    state.session_launch.use_gamescope = true;
    state.session_launch.enable_kwin = true;
    state.session_launch.allow_direct_fallback = true;
    let display = resolve_effective_display(&state.session_launch, false);
    let request = build_session_request_for_display(&state, &display).expect("request");
    assert!(!request.config.use_gamescope);
    let session = build_session_plan(&request).expect("plan");
    assert_eq!(
        session.plan.display,
        decksplit_runtime::plan::DisplayBackend::DirectBwrap
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn live_request_maps_explicit_aliases_devices_and_server_to_isolated_session_plan() {
    let dir = temp_dir("request");
    let mut state = live_state_with_devices(&dir);
    let request = build_session_request(&state).expect("request");
    assert_eq!(request.base_id, "foo");
    assert_eq!(request.server.as_deref(), Some("192.168.1.50:25565"));
    assert_eq!(request.slots.len(), 2);
    assert_eq!(request.slots[0].alias, "Kalle");
    assert_eq!(request.slots[1].alias, "Alina");
    assert_eq!(request.devices[0].event.host_path, dir.join("event-a.bin"));
    assert_eq!(request.devices[1].event.host_path, dir.join("event-b.bin"));
    assert_eq!(request.devices[0].js_siblings.len(), 1);
    assert_eq!(request.devices[0].hidraw_paths.len(), 1);
    assert!(!request.config.use_gamescope);

    let session = build_session_plan(&request).expect("plan");
    assert_eq!(session.slots.len(), 2);
    assert_eq!(
        session.plan.display,
        decksplit_runtime::plan::DisplayBackend::DirectBwrap
    );
    let args0 = session.plan.slots[0].argv_strings();
    assert!(args0.iter().any(|arg| arg == "launch-player"));
    assert!(
        args0
            .windows(2)
            .any(|pair| pair == ["--player-alias", "Kalle"])
    );
    assert!(
        args0
            .windows(2)
            .any(|pair| pair == ["--server", "192.168.1.50:25565"])
    );
    let args1 = session.plan.slots[1].argv_strings();
    assert!(
        args1
            .windows(2)
            .any(|pair| pair == ["--player-alias", "Alina"])
    );

    state.lobby.server.clear();
    let cleared = build_session_request(&state).expect("cleared request");
    assert_eq!(cleared.server.as_deref(), Some(""));
    let cleared_plan = build_session_plan(&cleared).expect("cleared plan");
    let cleared_args = cleared_plan.plan.slots[0].argv_strings();
    assert!(cleared_args.windows(2).any(|pair| pair == ["--server", ""]));

    state.controllers.last_snapshot = ControllerSnapshot::default();
    assert!(build_session_request(&state).is_err());
    state.catalog.mode = CatalogMode::Fixture;
    assert!(build_session_request(&state).is_err());
    let _ = fs::remove_dir_all(&dir);
}

fn event_lines(alias: &str) -> String {
    format!(
        "{{\"schema_version\":1,\"event\":\"prepared\",\"bridge_version\":\"0.4.3-bridge.1\",\"base_id\":\"foo\",\"player_alias\":\"{alias}\",\"instance_id\":\"decksplit-test\",\"controlify_detected\":false,\"fullscreen\":\"fullscreen:true\",\"warnings\":[\"Controlify not detected. Launch can continue.\"]}}\n\
{{\"schema_version\":1,\"event\":\"starting\",\"base_id\":\"foo\",\"player_alias\":\"{alias}\",\"instance_id\":\"decksplit-test\"}}\n"
    )
}

#[test]
fn bridge_events_update_preparation_warnings_running_and_clean_cancel() {
    let mut state = State::default();
    state.live_session.phase = Some(LiveSessionPhase {
        stage: LiveSessionStage::Preparing,
        slots: 1,
        layout: LayoutChoice::TopBottom,
        summary: "1 isolated slot(s) · 1280×800".into(),
    });
    state.live_session.slots = vec![LiveSlotUi {
        index: 0,
        player_id: "player-kalle".into(),
        display_name: "Kalle".into(),
        alias: "Kalle".into(),
        status: LiveSlotStatus::Preparing,
        controlify: None,
        warnings: Vec::new(),
    }];
    let mut events = parse_bridge_events(0, &event_lines("Kalle"));
    events.extend(parse_bridge_events(
        0,
        "{\"schema_version\":1,\"event\":\"child_started\",\"pid\":4242}\n",
    ));
    {
        let mut inbox = state.live_session.inbox.lock().unwrap();
        inbox.events.extend(events);
    }
    let mut tx = Tx::default();
    assert!(poll_session(&mut state, 1.0, &mut tx));
    assert_eq!(
        state.live_session.phase.as_ref().unwrap().stage,
        LiveSessionStage::Running
    );
    assert_eq!(
        state.live_session.slots[0].status,
        LiveSlotStatus::Running { pid: Some(4242) }
    );
    assert_eq!(state.live_session.slots[0].controlify, Some(false));
    assert!(
        state
            .live_session
            .warnings
            .iter()
            .any(|warning| warning.contains("Controlify not detected"))
    );
    assert!(
        state
            .events
            .iter()
            .any(|line| line.contains("Controlify not detected")
                && line.contains("launch continues"))
    );
    assert!(
        !state
            .events
            .iter()
            .any(|line| line.contains("SECRET") || line.contains("accessToken"))
    );

    state.cancel_live_session(&mut tx);
    assert_eq!(
        state.live_session.phase.as_ref().unwrap().stage,
        LiveSessionStage::Stopping
    );
    assert!(state.live_session.stop.load(Ordering::Relaxed));

    {
        let mut inbox = state.live_session.inbox.lock().unwrap();
        inbox.done = Some(crate::session_worker::SessionDone {
            cancelled: true,
            outcomes: Vec::new(),
            error: None,
            kwin_error: None,
            log_dir: PathBuf::from("/tmp/logs"),
        });
    }
    assert!(poll_session(&mut state, 1.0, &mut tx));
    assert!(state.live_session.phase.is_none());
    assert!(
        state
            .events
            .iter()
            .any(|line| line.contains("Session cancelled — owned slots stopped"))
    );
}

#[test]
fn session_failure_screen_keeps_error_and_dismiss_returns_cleanly() {
    let mut state = State::default();
    state.live_session.phase = Some(LiveSessionPhase {
        stage: LiveSessionStage::Preparing,
        slots: 1,
        layout: LayoutChoice::TopBottom,
        summary: "1 isolated slot(s) · 1280×800".into(),
    });
    {
        let mut inbox = state.live_session.inbox.lock().unwrap();
        inbox.done = Some(crate::session_worker::SessionDone {
            cancelled: false,
            outcomes: Vec::new(),
            error: Some("slot 0 stale evdev path: /dev/input/event99".into()),
            kwin_error: None,
            log_dir: PathBuf::from("/tmp/decksplit-logs"),
        });
    }
    let mut tx = Tx::default();
    assert!(poll_session(&mut state, 1.0, &mut tx));
    match &state.live_session.phase.as_ref().unwrap().stage {
        LiveSessionStage::Failed { message } => {
            assert!(message.contains("stale evdev path"));
        }
        other => panic!("expected failed, got {other:?}"),
    }
    assert!(
        state
            .events
            .iter()
            .any(|line| line.contains("Play could not start") && line.contains("stale evdev path"))
    );
    state.dismiss_live_failure(&mut tx);
    assert!(state.live_session.phase.is_none());
    assert!(
        state
            .events
            .iter()
            .any(|line| line.contains("Session failure dismissed — returned to lobby"))
    );
}
