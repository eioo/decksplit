//! DeckSplit M5: native Rune lobby with live controllers, Prism catalog and isolated explicit-player session launch.

#![forbid(unsafe_code)]

mod actions;
mod bridge_sync;
mod catalog;
mod catalog_actions;
mod catalog_install;
mod catalog_runtime;
mod controller_runtime;
mod controller_worker;
mod kwin_session;
mod labels;
mod lobby_view;
mod modals;
mod model;
mod pack_export;
mod scenes;
mod scenes_live;
mod session_events;
mod session_runtime;
mod session_worker;
mod theme;
mod ui;
mod view;

use std::ffi::OsString;
use std::path::PathBuf;

use controller_runtime::ControllerSource;
use model::State;
use rune::AppSpec;
use scenes::{
    scene_about, scene_ambiguous, scene_assignment, scene_assignment_conflict,
    scene_catalog_invalid, scene_catalog_loading, scene_catalog_missing_instances,
    scene_catalog_missing_prism, scene_catalog_missing_root, scene_catalog_open_prism,
    scene_catalog_pack_picker, scene_catalog_prefs_error, scene_catalog_ready, scene_catalog_stale,
    scene_connection, scene_controller_conflict, scene_controller_port, scene_controllers_virtual,
    scene_default, scene_disconnected, scene_four_players, scene_issues, scene_join,
    scene_launch_failure, scene_left_right, scene_logs, scene_long_names, scene_menu,
    scene_no_packs, scene_no_players, scene_one_player, scene_open_prism, scene_pack_picker,
    scene_player_details, scene_player_swap, scene_running, scene_settings, scene_swap_confirm,
    scene_swapped, scene_three_players, scene_warning,
};
use scenes_live::{
    scene_catalog_install_failed, scene_catalog_installing, scene_live_failed,
    scene_live_preparing, scene_live_running,
};
use session_runtime::SessionLaunchConfig;

fn resolve_launch_root() -> (PathBuf, String) {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let mut index = 0;
    let mut cli_root: Option<PathBuf> = None;
    while index < args.len() {
        if args[index] == "--root" {
            if let Some(value) = args.get(index + 1) {
                let path = PathBuf::from(value);
                if !path.as_os_str().is_empty() {
                    cli_root = Some(path);
                }
            }
            index += 2;
            continue;
        }
        if let Some(text) = args[index].to_str()
            && let Some(value) = text.strip_prefix("--root=")
            && !value.is_empty()
        {
            cli_root = Some(PathBuf::from(value));
        }
        index += 1;
    }
    if let Some(root) = cli_root {
        return (root, "--root".into());
    }
    let executable = std::env::current_exe().ok();
    let env_root = std::env::var_os(decksplit_prism::ROOT_ENV).map(PathBuf::from);
    let resolved = decksplit_prism::resolve_root(executable.as_deref(), env_root.as_deref());
    if resolved.from_env {
        return (resolved.root, decksplit_prism::ROOT_ENV.to_string());
    }
    match decksplit_prism::migrate_legacy_default_root(executable.as_deref()) {
        Ok(Some((legacy, current))) => {
            eprintln!(
                "DeckSplit: moved existing data folder {} to {}",
                legacy.display(),
                current.display()
            );
            (current, "default next to executable".to_string())
        }
        Ok(None) => (resolved.root, "default next to executable".to_string()),
        Err(reason) => {
            if let Some(legacy) = decksplit_prism::legacy_default_root(executable.as_deref())
                && legacy.is_dir()
            {
                eprintln!(
                    "DeckSplit: could not rename legacy data folder ({reason}); using {} in place",
                    legacy.display()
                );
                return (legacy, "legacy folder next to executable".to_string());
            }
            (resolved.root, "default next to executable".to_string())
        }
    }
}

fn resolve_prism_install_enabled() -> bool {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    if args.iter().any(|arg| arg == "--no-prism-install") {
        return false;
    }
    !matches!(
        std::env::var_os("DECKSPLIT_NO_PRISM_INSTALL"),
        Some(value) if !value.is_empty() && value != "0"
    )
}

fn resolve_controller_source() -> ControllerSource {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let mut index = 0;
    let mut cli_fixture: Option<PathBuf> = None;
    while index < args.len() {
        if args[index] == "--controllers-fixture" {
            if let Some(value) = args.get(index + 1) {
                let path = PathBuf::from(value);
                if !path.as_os_str().is_empty() {
                    cli_fixture = Some(path);
                }
            }
            index += 2;
            continue;
        }
        if let Some(text) = args[index].to_str()
            && let Some(value) = text.strip_prefix("--controllers-fixture=")
            && !value.is_empty()
        {
            cli_fixture = Some(PathBuf::from(value));
        }
        index += 1;
    }
    if let Some(path) = cli_fixture {
        return ControllerSource::Replay(path);
    }
    if let Some(path) = std::env::var_os("DECKSPLIT_CONTROLLERS_FIXTURE")
        .map(PathBuf::from)
        .filter(|path| !path.as_os_str().is_empty())
    {
        return ControllerSource::Replay(path);
    }
    ControllerSource::Host
}

fn resolve_session_launch_config() -> SessionLaunchConfig {
    let mut config = SessionLaunchConfig::default();
    if let Some(value) = std::env::var_os("DECKSPLIT_RUNTIME_DISPLAY") {
        if value == "direct" {
            config.use_gamescope = false;
            config.enable_kwin = false;
            config.allow_direct_fallback = false;
        } else if value == "gamescope" {
            config.use_gamescope = true;
            config.allow_direct_fallback = false;
        }
    }
    if let Some(path) = std::env::var_os("DECKSPLIT_BRIDGE")
        .map(PathBuf::from)
        .filter(|path| !path.as_os_str().is_empty())
    {
        config.bridge_script = Some(path);
    }
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let mut index = 0;
    while index < args.len() {
        let text = args[index].to_string_lossy();
        if text == "--runtime-display" {
            if let Some(value) = args.get(index + 1).and_then(|value| value.to_str()) {
                if value == "direct" {
                    config.use_gamescope = false;
                    config.enable_kwin = false;
                    config.allow_direct_fallback = false;
                } else if value == "gamescope" {
                    config.use_gamescope = true;
                    config.allow_direct_fallback = false;
                }
            }
            index += 2;
            continue;
        }
        if let Some(value) = text.strip_prefix("--runtime-display=") {
            if value == "direct" {
                config.use_gamescope = false;
                config.enable_kwin = false;
                config.allow_direct_fallback = false;
            } else if value == "gamescope" {
                config.use_gamescope = true;
                config.allow_direct_fallback = false;
            }
            index += 1;
            continue;
        }
        if text == "--bridge" {
            if let Some(value) = args.get(index + 1).map(PathBuf::from)
                && !value.as_os_str().is_empty()
            {
                config.bridge_script = Some(value);
            }
            index += 2;
            continue;
        }
        if let Some(value) = text.strip_prefix("--bridge=")
            && !value.is_empty()
        {
            config.bridge_script = Some(PathBuf::from(value));
        }
        index += 1;
    }
    config
}

fn main() {
    kwin_session::maybe_wrap_in_kwin();
    let (root, source) = resolve_launch_root();
    let controller_source = resolve_controller_source();
    let session_launch = resolve_session_launch_config();
    let prism_install_enabled = resolve_prism_install_enabled();
    let spec = AppSpec::<State> {
        scenes: &[
            ("default", scene_default),
            ("four-players", scene_four_players),
            ("three-players", scene_three_players),
            ("one-player", scene_one_player),
            ("no-players", scene_no_players),
            ("no-packs", scene_no_packs),
            ("ambiguous", scene_ambiguous),
            ("disconnected", scene_disconnected),
            ("warning", scene_warning),
            ("long-names", scene_long_names),
            ("left-right", scene_left_right),
            ("swapped", scene_swapped),
            ("player-details", scene_player_details),
            ("player-swap", scene_player_swap),
            ("swap-confirm", scene_swap_confirm),
            ("assignment", scene_assignment),
            ("assignment-conflict", scene_assignment_conflict),
            ("join", scene_join),
            ("connection", scene_connection),
            ("issues", scene_issues),
            ("open-prism", scene_open_prism),
            ("menu", scene_menu),
            ("running", scene_running),
            ("launch-failure", scene_launch_failure),
            ("pack-picker", scene_pack_picker),
            ("settings", scene_settings),
            ("logs", scene_logs),
            ("about", scene_about),
            ("catalog-ready", scene_catalog_ready),
            ("catalog-loading", scene_catalog_loading),
            ("catalog-missing-root", scene_catalog_missing_root),
            ("catalog-missing-prism", scene_catalog_missing_prism),
            ("catalog-missing-instances", scene_catalog_missing_instances),
            ("catalog-installing", scene_catalog_installing),
            ("catalog-install-failed", scene_catalog_install_failed),
            ("catalog-stale", scene_catalog_stale),
            ("catalog-invalid", scene_catalog_invalid),
            ("catalog-prefs-error", scene_catalog_prefs_error),
            ("catalog-pack-picker", scene_catalog_pack_picker),
            ("catalog-open-prism", scene_catalog_open_prism),
            ("controller-conflict", scene_controller_conflict),
            ("controller-port", scene_controller_port),
            ("controllers-virtual", scene_controllers_virtual),
            ("live-preparing", scene_live_preparing),
            ("live-running", scene_live_running),
            ("live-failed", scene_live_failed),
        ],
        min_size: Some((720.0, 540.0)),
        setup: Some(|s: &mut State, waker: rune::Waker| {
            catalog::setup_catalog(s, waker.clone());
            controller_runtime::setup_controller_runtime(s, waker.clone());
            session_runtime::setup_session_runtime(s, waker.clone());
            pack_export::setup_pack_export(s, waker);
        }),
        poll: Some(model::poll),
        ..AppSpec::new(
            "DeckSplit — M5 isolated Minecraft session",
            (1280.0, 800.0),
            State::default,
            view::view,
        )
    };
    let app = spec.with_init(move || {
        State::live(
            root,
            source,
            controller_source,
            session_launch,
            prism_install_enabled,
        )
    });
    let ready_handle = app.handle();
    app.on_ready(move |_| {
        let handle = ready_handle.clone();
        handle.update(|s, tx| s.ensure_initial_scan(tx));
    })
    .on_focus(model::on_window_focus)
    .run();
}
