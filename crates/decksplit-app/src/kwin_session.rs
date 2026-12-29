//! SteamOS Gaming Mode nested KWin session bootstrap.
//!
//! Gaming Mode runs under Gamescope without an `org.kde.KWin` DBus service. Like PartyDeck, DeckSplit
//! starts a nested full-screen `kwin_wayland` session so split-screen slots can be tiled through the
//! KWin DBus script. The inner app is marked via `DECKSPLIT_KWIN_NESTED` to avoid recursive wrapping.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Command;

use decksplit_runtime::{find_executable, gaming_mode_plan};

const NESTED_ENV: &str = "DECKSPLIT_KWIN_NESTED";
const SCREEN_WIDTH: u32 = 1280;
const SCREEN_HEIGHT: u32 = 800;

fn is_gaming_desktop(value: Option<&OsStr>) -> bool {
    value.and_then(|value| value.to_str()).is_some_and(|value| {
        value
            .split(':')
            .any(|part| part.eq_ignore_ascii_case("gamescope"))
    })
}

fn wants_direct_display(args: &[OsString]) -> bool {
    let env_direct =
        std::env::var_os("DECKSPLIT_RUNTIME_DISPLAY").is_some_and(|value| value == "direct");
    env_direct
        || args
            .windows(2)
            .any(|pair| pair[0] == "--runtime-display" && pair[1] == "direct")
        || args.iter().any(|arg| arg == "--runtime-display=direct")
}

fn should_wrap(
    explicit_kwin: bool,
    gaming_desktop: bool,
    nested: bool,
    direct: bool,
    kwin_available: bool,
) -> bool {
    !nested && kwin_available && !direct && (explicit_kwin || gaming_desktop)
}

fn inner_args(executable: &Path, args: &[OsString]) -> Vec<String> {
    let mut out = vec![executable.to_string_lossy().into_owned()];
    out.extend(
        args.iter()
            .filter(|arg| *arg != "--kwin")
            .map(|arg| arg.to_string_lossy().into_owned()),
    );
    out
}

fn executable_path() -> PathBuf {
    std::env::current_exe().unwrap_or_else(|_| {
        std::env::args_os()
            .next()
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("decksplit-app"))
    })
}

/// Re-launch the app inside a nested `kwin_wayland` session when running under SteamOS Gaming Mode.
pub fn maybe_wrap_in_kwin() {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let explicit_kwin = args.iter().any(|arg| arg == "--kwin");
    let gaming_desktop = is_gaming_desktop(std::env::var_os("XDG_CURRENT_DESKTOP").as_deref());
    let nested = std::env::var_os(NESTED_ENV).is_some();
    let direct = wants_direct_display(&args);
    let kwin_available = find_executable(Path::new("kwin_wayland")).is_some();
    if !should_wrap(
        explicit_kwin,
        gaming_desktop,
        nested,
        direct,
        kwin_available,
    ) {
        return;
    }
    let inner = inner_args(&executable_path(), &args);
    let plan = gaming_mode_plan(SCREEN_WIDTH, SCREEN_HEIGHT, &inner);
    let mut command = Command::new(&plan.program);
    command.args(&plan.args);
    for (key, value) in &plan.env {
        command.env(key, value);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        let error = command.exec();
        eprintln!("DeckSplit: failed to start kwin_wayland: {error}");
        std::process::exit(1);
    }
    #[cfg(not(unix))]
    match command.spawn() {
        Ok(_) => std::process::exit(0),
        Err(error) => {
            eprintln!("DeckSplit: failed to start kwin_wayland: {error}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_only_gaming_mode_or_explicit_kwin_once() {
        assert!(should_wrap(false, true, false, false, true));
        assert!(should_wrap(true, false, false, false, true));
        assert!(!should_wrap(false, true, true, false, true));
        assert!(!should_wrap(false, true, false, true, true));
        assert!(!should_wrap(false, true, false, false, false));
        assert!(!should_wrap(false, false, false, false, true));
    }

    #[test]
    fn detects_gamescope_desktop_components() {
        assert!(is_gaming_desktop(Some(OsStr::new("gamescope"))));
        assert!(is_gaming_desktop(Some(OsStr::new("KDE:gamescope"))));
        assert!(!is_gaming_desktop(Some(OsStr::new("KDE"))));
        assert!(!is_gaming_desktop(None));
    }

    #[test]
    fn inner_args_keep_root_and_drop_kwin_marker() {
        let executable = Path::new("/home/deck/Applications/DeckSplit/decksplit-app");
        let args = vec![
            OsString::from("--kwin"),
            OsString::from("--root"),
            OsString::from("/path with space"),
        ];
        assert_eq!(
            inner_args(executable, &args),
            vec![
                "/home/deck/Applications/DeckSplit/decksplit-app",
                "--root",
                "/path with space",
            ]
        );
    }
}
