//! KWin split-screen script and Gaming Mode command planning.
//!
//! The scripts are copied verbatim from PartyDeck v0.8.7-f (MIT); see `assets/PROVENANCE.md`.
//! KWin DBus calls are only executed when explicitly requested by the CLI. Tests verify the
//! command plan but do not load scripts into the host KWin session.

use std::fs;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use decksplit_core::geometry::LayoutChoice;

use crate::plan::{RuntimeError, find_executable};

const KWIN_HORIZONTAL: &str = include_str!("../assets/splitscreen_kwin.js");
const KWIN_VERTICAL: &str = include_str!("../assets/splitscreen_kwin_vertical.js");
const KWIN_PLUGIN_NAME: &str = "splitscreen";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KwinScriptKind {
    Horizontal,
    Vertical,
}

pub fn kwin_kind_for_layout(slots: usize, layout: LayoutChoice) -> KwinScriptKind {
    if slots == 2 && layout.resolve(slots) == LayoutChoice::LeftRight {
        KwinScriptKind::Vertical
    } else {
        KwinScriptKind::Horizontal
    }
}

pub fn script_source(kind: KwinScriptKind) -> &'static str {
    match kind {
        KwinScriptKind::Horizontal => KWIN_HORIZONTAL,
        KwinScriptKind::Vertical => KWIN_VERTICAL,
    }
}

pub fn write_script(kind: KwinScriptKind, directory: &Path) -> Result<PathBuf, RuntimeError> {
    fs::create_dir_all(directory).map_err(|error| RuntimeError::Io {
        context: "create KWin script directory".into(),
        message: error.to_string(),
    })?;
    let name = match kind {
        KwinScriptKind::Horizontal => "splitscreen_kwin.js",
        KwinScriptKind::Vertical => "splitscreen_kwin_vertical.js",
    };
    let path = directory.join(name);
    let mut file = fs::OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .mode(0o600)
        .open(&path)
        .map_err(|error| RuntimeError::Io {
            context: "create KWin script".into(),
            message: error.to_string(),
        })?;
    file.write_all(script_source(kind).as_bytes())
        .map_err(|error| RuntimeError::Io {
            context: "write KWin script".into(),
            message: error.to_string(),
        })?;
    Ok(path)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandSpec {
    pub program: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
}

impl CommandSpec {
    pub fn argv(&self) -> Vec<String> {
        let mut out = vec![self.program.clone()];
        out.extend(self.args.iter().cloned());
        out
    }
}

/// Resolve `qdbus6` or `qdbus` without executing anything.
pub fn find_kwin_dbus_tool() -> Option<&'static str> {
    ["qdbus6", "qdbus"]
        .into_iter()
        .find(|tool| find_executable(Path::new(tool)).is_some())
}

pub fn start_kwin_commands(tool: &str, script_path: &Path) -> Vec<CommandSpec> {
    let script = script_path.to_string_lossy().into_owned();
    vec![
        CommandSpec {
            program: tool.into(),
            args: vec![
                "org.kde.KWin".into(),
                "/Scripting".into(),
                "org.kde.kwin.Scripting.loadScript".into(),
                script,
                KWIN_PLUGIN_NAME.into(),
            ],
            env: Vec::new(),
        },
        CommandSpec {
            program: tool.into(),
            args: vec![
                "org.kde.KWin".into(),
                "/Scripting".into(),
                "org.kde.kwin.Scripting.start".into(),
            ],
            env: Vec::new(),
        },
    ]
}

pub fn stop_kwin_commands(tool: &str) -> Vec<CommandSpec> {
    vec![CommandSpec {
        program: tool.into(),
        args: vec![
            "org.kde.KWin".into(),
            "/Scripting".into(),
            "org.kde.kwin.Scripting.unloadScript".into(),
            KWIN_PLUGIN_NAME.into(),
        ],
        env: Vec::new(),
    }]
}

fn run_commands(commands: &[CommandSpec]) -> Result<(), RuntimeError> {
    for command in commands {
        let status = Command::new(&command.program)
            .args(&command.args)
            .status()
            .map_err(|error| RuntimeError::Io {
                context: format!("run {}", command.program),
                message: error.to_string(),
            })?;
        if !status.success() {
            return Err(RuntimeError::Io {
                context: format!("KWin DBus command {}", command.program),
                message: format!("exited with {status}"),
            });
        }
    }
    Ok(())
}

pub fn start_kwin_script(kind: KwinScriptKind, directory: &Path) -> Result<(), RuntimeError> {
    let tool = find_kwin_dbus_tool().ok_or_else(|| RuntimeError::MissingDependency {
        name: "qdbus6/qdbus".into(),
    })?;
    let script = write_script(kind, directory)?;
    run_commands(&start_kwin_commands(tool, &script))
}

pub fn stop_kwin_script() -> Result<(), RuntimeError> {
    let Some(tool) = find_kwin_dbus_tool() else {
        return Ok(());
    };
    run_commands(&stop_kwin_commands(tool))
}

/// Preserve PartyDeck's Gaming Mode `kwin_wayland` session wrapper shape. Hardware validation
/// on SteamOS Gaming Mode remains pending.
fn shell_quote(arg: &str) -> String {
    format!("\"{}\"", arg.replace('\\', "\\\\").replace('"', "\\\""))
}

pub fn gaming_mode_plan(width: u32, height: u32, inner_args: &[String]) -> CommandSpec {
    let inner = inner_args
        .iter()
        .map(|arg| shell_quote(arg))
        .collect::<Vec<_>>()
        .join(" ");
    CommandSpec {
        program: "kwin_wayland".into(),
        args: vec![
            "--xwayland".into(),
            "--width".into(),
            width.to_string(),
            "--height".into(),
            height.to_string(),
            "--exit-with-session".into(),
            inner,
        ],
        env: vec![
            ("DECKSPLIT_SCREEN_WIDTH".into(), width.to_string()),
            ("DECKSPLIT_SCREEN_HEIGHT".into(), height.to_string()),
            ("DECKSPLIT_KWIN_NESTED".into(), "1".into()),
        ],
    }
}
