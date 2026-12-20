//! DeckSplit M3: read-only Prism catalog, live controller discovery/navigation and remembered assignments; still no game launch.

#![forbid(unsafe_code)]

mod actions;
mod catalog;
mod catalog_actions;
mod catalog_runtime;
mod controller_runtime;
mod controller_worker;
mod labels;
mod lobby_view;
mod modals;
mod model;
mod scenes;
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
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let env_root = std::env::var_os(decksplit_prism::ROOT_ENV).map(PathBuf::from);
    let resolved = decksplit_prism::resolve_root(home.as_deref(), env_root.as_deref());
    let source = if resolved.from_env {
        decksplit_prism::ROOT_ENV.to_string()
    } else {
        "default ~/partydeck-minecraft".to_string()
    };
    (resolved.root, source)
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

fn main() {
    let (root, source) = resolve_launch_root();
    let controller_source = resolve_controller_source();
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
            ("catalog-stale", scene_catalog_stale),
            ("catalog-invalid", scene_catalog_invalid),
            ("catalog-prefs-error", scene_catalog_prefs_error),
            ("catalog-pack-picker", scene_catalog_pack_picker),
            ("catalog-open-prism", scene_catalog_open_prism),
            ("controller-conflict", scene_controller_conflict),
            ("controller-port", scene_controller_port),
            ("controllers-virtual", scene_controllers_virtual),
        ],
        min_size: Some((720.0, 540.0)),
        setup: Some(|s: &mut State, waker: rune::Waker| {
            catalog::setup_catalog(s, waker.clone());
            controller_runtime::setup_controller_runtime(s, waker);
        }),
        poll: Some(model::poll),
        ..AppSpec::new(
            "DeckSplit — M3 controllers and Prism catalog",
            (1280.0, 800.0),
            State::default,
            view::view,
        )
    };
    let app = spec.with_init(move || State::live(root, source, controller_source));
    let ready_handle = app.handle();
    app.on_ready(move |_| {
        let handle = ready_handle.clone();
        handle.update(|s, tx| s.ensure_initial_scan(tx));
    })
    .run();
}
