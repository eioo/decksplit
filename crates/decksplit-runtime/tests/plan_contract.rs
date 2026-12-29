use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use decksplit_core::geometry::LayoutChoice;
use decksplit_platform::DeviceClass;
use decksplit_runtime::kwin::{
    KwinScriptKind, gaming_mode_plan, kwin_kind_for_layout, script_source, start_kwin_commands,
    stop_kwin_commands, write_script,
};
use decksplit_runtime::plan::{
    DeviceNode, DisplayBackend, PadFilter, RuntimeConfig, RuntimeDevice, RuntimeError,
    RuntimeRequest, SlotRequest, build_plan, sanitized_summary, select_bwrap, validate_plan,
};

fn node(path: &str) -> DeviceNode {
    DeviceNode::same(path)
}

fn gamepad(event: &str, js: &[&str], hidraw: &[&str]) -> RuntimeDevice {
    RuntimeDevice {
        class: DeviceClass::Gamepad,
        enabled: true,
        event: node(event),
        js_siblings: js.iter().map(|path| node(path)).collect(),
        hidraw_paths: hidraw.iter().map(|path| node(path)).collect(),
    }
}

fn slot(label: &str, program: &str, devices: &[usize], monitor: usize) -> SlotRequest {
    let mut slot = SlotRequest::new(label, program, "/tmp");
    slot.devices = devices.to_vec();
    slot.monitor = monitor;
    slot.args = vec!["--slot".into(), label.to_string()];
    slot
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("decksplit-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn matches_partydeck_gamescope_bwrap_command_contract() {
    let request = RuntimeRequest {
        screen_width: 1280,
        screen_height: 800,
        layout: LayoutChoice::TopBottom,
        devices: vec![
            gamepad("/dev/input/event10", &["/dev/input/js0"], &["/dev/hidraw3"]),
            gamepad("/dev/input/event11", &[], &["/dev/hidraw4"]),
            RuntimeDevice {
                class: DeviceClass::Keyboard,
                enabled: true,
                event: node("/dev/input/event20"),
                js_siblings: Vec::new(),
                hidraw_paths: Vec::new(),
            },
        ],
        slots: vec![
            slot("alpha", "/opt/probe", &[0], 0),
            slot("beta", "/opt/probe", &[1], 1),
        ],
        config: RuntimeConfig {
            kbm_support: true,
            gamescope_sdl_backend: true,
            ..RuntimeConfig::default()
        },
    };
    let plan = build_plan(&request).unwrap();
    assert_eq!(plan.display, DisplayBackend::Gamescope);
    assert_eq!(plan.slots[0].rect.x, 0);
    assert_eq!(plan.slots[0].rect.y, 0);
    assert_eq!(plan.slots[0].rect.w, 1280);
    assert_eq!(plan.slots[0].rect.h, 400);
    assert_eq!(plan.slots[1].rect.y, 400);

    assert_eq!(
        plan.slots[0].argv_strings(),
        [
            "gamescope",
            "-W",
            "1280",
            "-H",
            "400",
            "--backend=sdl",
            "--display-index=0",
            "--",
            "bwrap",
            "--die-with-parent",
            "--dev-bind",
            "/",
            "/",
            "--tmpfs",
            "/tmp",
            "--tmpfs",
            "/dev/input",
            "--dev-bind",
            "/dev/input/event10",
            "/dev/input/event10",
            "--dev-bind",
            "/dev/input/js0",
            "/dev/input/js0",
            "--bind",
            "/dev/null",
            "/dev/hidraw4",
            "--dev-bind",
            "/dev/input/event20",
            "/dev/input/event20",
            "/opt/probe",
            "--slot",
            "alpha",
        ]
    );
    assert_eq!(
        plan.slots[1].argv_strings(),
        [
            "gamescope",
            "-W",
            "1280",
            "-H",
            "400",
            "--backend=sdl",
            "--display-index=1",
            "--",
            "bwrap",
            "--die-with-parent",
            "--dev-bind",
            "/",
            "/",
            "--tmpfs",
            "/tmp",
            "--tmpfs",
            "/dev/input",
            "--bind",
            "/dev/null",
            "/dev/hidraw3",
            "--dev-bind",
            "/dev/input/event11",
            "/dev/input/event11",
            "--dev-bind",
            "/dev/input/event20",
            "/dev/input/event20",
            "/opt/probe",
            "--slot",
            "beta",
        ]
    );
    assert_eq!(
        plan.slots[0].env,
        [
            ("SDL_VIDEODRIVER".into(), "x11".into()),
            ("SDL_JOYSTICK_HIDAPI".into(), "0".into()),
            ("ENABLE_GAMESCOPE_WSI".into(), "0".into()),
        ]
    );
}

#[test]
fn geometry_and_kbm_flags_follow_core_layout_contract() {
    let request = RuntimeRequest {
        screen_width: 1280,
        screen_height: 800,
        layout: LayoutChoice::LeftRight,
        devices: vec![
            RuntimeDevice {
                class: DeviceClass::Keyboard,
                enabled: true,
                event: node("/dev/input/event20"),
                js_siblings: Vec::new(),
                hidraw_paths: Vec::new(),
            },
            RuntimeDevice {
                class: DeviceClass::Mouse,
                enabled: true,
                event: node("/dev/input/mouse0"),
                js_siblings: Vec::new(),
                hidraw_paths: Vec::new(),
            },
        ],
        slots: vec![
            slot("left", "/opt/probe", &[0, 1], 0),
            slot("right", "/opt/probe", &[], 0),
        ],
        config: RuntimeConfig {
            gamescope_force_grab_cursor: true,
            pad_filter: PadFilter::All,
            ..RuntimeConfig::default()
        },
    };
    let plan = build_plan(&request).unwrap();
    assert_eq!((plan.slots[0].rect.w, plan.slots[0].rect.h), (640, 800));
    assert_eq!((plan.slots[1].rect.x, plan.slots[1].rect.w), (640, 640));
    let argv = plan.slots[0].argv_strings();
    assert_eq!(
        &argv[..14],
        [
            "gamescope",
            "-W",
            "640",
            "-H",
            "800",
            "--force-grab-cursor",
            "--backend=sdl",
            "--display-index=0",
            "--backend-disable-keyboard",
            "--backend-disable-mouse",
            "--libinput-hold-dev=/dev/input/event20,/dev/input/mouse0,",
            "--grab",
            "--",
            "bwrap",
        ]
    );
    assert_eq!(
        plan.slots[0].env_value("SDL_GAMECONTROLLER_ALLOW_STEAM_VIRTUAL_GAMEPAD"),
        Some("1")
    );
}

#[test]
fn direct_bwrap_mode_and_pad_filter_contract() {
    let request = RuntimeRequest {
        screen_width: 1280,
        screen_height: 800,
        layout: LayoutChoice::TopBottom,
        devices: Vec::new(),
        slots: vec![
            slot("a", "/opt/probe", &[], 0),
            slot("b", "/opt/probe", &[], 0),
        ],
        config: RuntimeConfig {
            use_gamescope: false,
            pad_filter: PadFilter::OnlySteamInput,
            ..RuntimeConfig::default()
        },
    };
    let plan = build_plan(&request).unwrap();
    assert_eq!(plan.display, DisplayBackend::DirectBwrap);
    assert!(plan.gamescope.is_none());
    let argv = plan.slots[0].argv_strings();
    assert_eq!(argv[0], "bwrap");
    assert_eq!(argv[1], "--die-with-parent");
    assert_eq!(
        plan.slots[0].env_value("SDL_GAMECONTROLLER_ALLOW_STEAM_VIRTUAL_GAMEPAD"),
        Some("1")
    );
    assert_eq!(
        plan.slots[0].env_value("SDL_GAMECONTROLLER_IGNORE_DEVICES"),
        Some("")
    );
}

#[test]
fn validation_reports_missing_dependency_stale_device_and_bad_program() {
    let dir = temp_dir("runtime-validate");
    let executable = dir.join("probe");
    fs::write(&executable, "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(&executable, fs::Permissions::from_mode(0o700)).unwrap();

    let mut base_slot = SlotRequest::new("slot", &executable, &dir);
    base_slot.devices = vec![0];
    let request = RuntimeRequest {
        screen_width: 1280,
        screen_height: 800,
        layout: LayoutChoice::TopBottom,
        devices: vec![gamepad("/does/not/exist/event99", &[], &[])],
        slots: vec![base_slot.clone()],
        config: RuntimeConfig {
            use_gamescope: false,
            bwrap: PathBuf::from("/bin/sh"),
            ..RuntimeConfig::default()
        },
    };
    let plan = build_plan(&request).unwrap();
    assert!(matches!(
        validate_plan(&plan),
        Err(RuntimeError::StaleDevicePath { .. })
    ));

    let mut standalone_slot = base_slot.clone();
    standalone_slot.devices.clear();
    let request = RuntimeRequest {
        screen_width: 1280,
        screen_height: 800,
        layout: LayoutChoice::TopBottom,
        devices: Vec::new(),
        slots: vec![standalone_slot],
        config: RuntimeConfig {
            use_gamescope: false,
            bwrap: PathBuf::from("/definitely/missing/bwrap"),
            ..RuntimeConfig::default()
        },
    };
    let plan = build_plan(&request).unwrap();
    assert_eq!(
        validate_plan(&plan),
        Err(RuntimeError::MissingDependency {
            name: "/definitely/missing/bwrap".into()
        })
    );

    let mut bad_slot = base_slot;
    bad_slot.devices.clear();
    bad_slot.program = dir.join("missing-probe");
    let request = RuntimeRequest {
        screen_width: 1280,
        screen_height: 800,
        layout: LayoutChoice::TopBottom,
        devices: Vec::new(),
        slots: vec![bad_slot],
        config: RuntimeConfig {
            use_gamescope: false,
            bwrap: PathBuf::from("/bin/sh"),
            ..RuntimeConfig::default()
        },
    };
    let plan = build_plan(&request).unwrap();
    assert!(matches!(
        validate_plan(&plan),
        Err(RuntimeError::InvalidExecutable { .. })
    ));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn sanitized_summary_omits_paths_and_env_values() {
    let mut slot0 = slot("alpha", "/secret/path/probe", &[0], 0);
    slot0
        .env
        .push(("SESSION_TOKEN".into(), "super-secret".into()));
    let request = RuntimeRequest {
        screen_width: 1280,
        screen_height: 800,
        layout: LayoutChoice::TopBottom,
        devices: vec![gamepad("/dev/input/event10", &[], &[])],
        slots: vec![slot0, slot("beta", "/secret/path/probe", &[], 0)],
        config: RuntimeConfig::default(),
    };
    let plan = build_plan(&request).unwrap();
    let summary = sanitized_summary(&plan);
    assert!(summary.contains("slot[0] label=alpha panel=1280x400"));
    assert!(summary.contains("SESSION_TOKEN"));
    assert!(!summary.contains("super-secret"));
    assert!(!summary.contains("/secret/path/probe"));
    assert!(!summary.contains("/dev/input/event10"));
    assert!(!summary.contains("/dev/hidraw"));
}

#[test]
fn appimage_bwrap_selection_mirrors_partydeck_host_preference() {
    let dir = temp_dir("runtime-bwrap");
    let appdir = dir.join("AppDir");
    let host_bin = dir.join("hostbin");
    fs::create_dir_all(appdir.join("usr/bin")).unwrap();
    fs::create_dir_all(&host_bin).unwrap();
    fs::write(appdir.join("usr/bin/bwrap"), "").unwrap();
    fs::write(host_bin.join("bwrap"), "").unwrap();
    let path = std::env::join_paths([appdir.join("usr/bin"), host_bin.clone()]).unwrap();

    let (selected, warned) = select_bwrap(false, None, Some(&path));
    assert_eq!(selected, PathBuf::from("bwrap"));
    assert!(!warned);

    let (selected, warned) = select_bwrap(true, Some(&appdir), Some(&path));
    assert_eq!(selected, host_bin.join("bwrap"));
    assert!(!warned);

    let only_app: OsString = std::env::join_paths([appdir.join("usr/bin")]).unwrap();
    let (selected, warned) = select_bwrap(true, Some(&appdir), Some(&only_app));
    assert_eq!(selected, PathBuf::from("bwrap"));
    assert!(warned);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn kwin_scripts_and_gaming_mode_commands_are_planned_without_execution() {
    assert_eq!(
        kwin_kind_for_layout(2, LayoutChoice::LeftRight),
        KwinScriptKind::Vertical
    );
    assert_eq!(
        kwin_kind_for_layout(2, LayoutChoice::TopBottom),
        KwinScriptKind::Horizontal
    );
    assert_eq!(
        kwin_kind_for_layout(4, LayoutChoice::Automatic),
        KwinScriptKind::Horizontal
    );
    assert!(script_source(KwinScriptKind::Vertical).contains("gamescopeSplitscreen"));
    assert!(script_source(KwinScriptKind::Horizontal).contains("gamescopeSplitscreen"));

    let dir = temp_dir("runtime-kwin");
    let script = write_script(KwinScriptKind::Horizontal, &dir).unwrap();
    assert_eq!(
        fs::read_to_string(&script).unwrap(),
        script_source(KwinScriptKind::Horizontal)
    );
    assert_eq!(
        fs::metadata(&script).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let start = start_kwin_commands("qdbus6", &script);
    assert_eq!(start.len(), 2);
    assert_eq!(
        start[0].argv(),
        [
            "qdbus6",
            "org.kde.KWin",
            "/Scripting",
            "org.kde.kwin.Scripting.loadScript",
            script.to_str().unwrap(),
            "splitscreen",
        ]
    );
    assert_eq!(start[1].argv()[3], "org.kde.kwin.Scripting.start");
    let stop = stop_kwin_commands("qdbus6");
    assert_eq!(stop.len(), 1);
    assert_eq!(
        stop[0].argv()[3..],
        ["org.kde.kwin.Scripting.unloadScript", "splitscreen"]
    );

    let gaming = gaming_mode_plan(1280, 800, &["decksplit-app".into(), "run".into()]);
    assert_eq!(
        gaming.argv(),
        [
            "kwin_wayland",
            "--xwayland",
            "--width",
            "1280",
            "--height",
            "800",
            "--exit-with-session",
            "\"decksplit-app\" \"run\"",
        ]
    );
    assert_eq!(
        gaming.env,
        [
            ("DECKSPLIT_SCREEN_WIDTH".into(), "1280".into()),
            ("DECKSPLIT_SCREEN_HEIGHT".into(), "800".into()),
            ("DECKSPLIT_KWIN_NESTED".into(), "1".into()),
        ]
    );
    let escaped = gaming_mode_plan(1280, 800, &["/path with space".into(), "a\"b".into()]);
    assert_eq!(
        escaped.args.last().unwrap(),
        "\"/path with space\" \"a\\\"b\""
    );
    let _ = fs::remove_dir_all(&dir);
    let _ = Path::new("/tmp");
}
