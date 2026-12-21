//! Runtime preflight validation and executable resolution.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use decksplit_platform::DeviceClass;

use crate::error::RuntimeError;
use crate::plan::RuntimePlan;

pub fn is_executable(path: &Path) -> bool {
    match std::fs::metadata(path) {
        Ok(meta) if meta.is_file() => meta.permissions().mode() & 0o111 != 0,
        _ => false,
    }
}

/// Resolve a binary path, searching PATH for bare names.
pub fn find_executable(program: &Path) -> Option<PathBuf> {
    if program.components().count() > 1 || program.is_absolute() {
        return is_executable(program).then(|| program.to_path_buf());
    }
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(program);
        if is_executable(&candidate) {
            return Some(candidate);
        }
    }
    None
}

/// Validate dependencies, executables, working directories and device paths before spawning.
pub fn validate_plan(plan: &RuntimePlan) -> Result<(), RuntimeError> {
    if let Some(gamescope) = &plan.gamescope
        && find_executable(gamescope).is_none()
    {
        return Err(RuntimeError::MissingDependency {
            name: gamescope.display().to_string(),
        });
    }
    if find_executable(&plan.bwrap).is_none() {
        return Err(RuntimeError::MissingDependency {
            name: plan.bwrap.display().to_string(),
        });
    }
    if !Path::new("/dev/null").exists() {
        return Err(RuntimeError::StaleDevicePath {
            slot: None,
            role: "null device",
            path: PathBuf::from("/dev/null"),
        });
    }

    for slot in &plan.slots {
        if !slot.cwd.is_dir() {
            return Err(RuntimeError::MissingWorkingDirectory {
                slot: slot.index,
                path: slot.cwd.clone(),
            });
        }
        if find_executable(&slot.slot_program).is_none() {
            return Err(RuntimeError::InvalidExecutable {
                slot: slot.index,
                path: slot.slot_program.clone(),
            });
        }

        for (device_index, device) in plan.devices.iter().enumerate() {
            let mask = !device.enabled
                || (!slot.assigned_devices.contains(&device_index)
                    && device.class == DeviceClass::Gamepad);
            if mask {
                for hidraw in &device.hidraw_paths {
                    if !hidraw.host_path.exists() {
                        return Err(RuntimeError::StaleDevicePath {
                            slot: Some(slot.index),
                            role: "hidraw",
                            path: hidraw.host_path.clone(),
                        });
                    }
                }
            } else {
                if !device.event.host_path.exists() {
                    return Err(RuntimeError::StaleDevicePath {
                        slot: Some(slot.index),
                        role: "evdev",
                        path: device.event.host_path.clone(),
                    });
                }
                for js in &device.js_siblings {
                    if !js.host_path.exists() {
                        return Err(RuntimeError::StaleDevicePath {
                            slot: Some(slot.index),
                            role: "joystick",
                            path: js.host_path.clone(),
                        });
                    }
                }
            }
        }
    }
    Ok(())
}

/// Resolve the bwrap executable for AppImage-style launches like PartyDeck `host_bwrap`.
pub fn select_bwrap(
    is_appimage: bool,
    appdir: Option<&Path>,
    path_var: Option<&std::ffi::OsStr>,
) -> (PathBuf, bool) {
    if !is_appimage {
        return (PathBuf::from("bwrap"), false);
    }
    if let Some(path_var) = path_var {
        for dir in std::env::split_paths(path_var) {
            if appdir.is_some_and(|appdir| dir.starts_with(appdir)) {
                continue;
            }
            let candidate = dir.join("bwrap");
            if candidate.is_file() {
                return (candidate, false);
            }
        }
    }
    (PathBuf::from("bwrap"), true)
}
