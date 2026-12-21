//! Runtime error type shared by planning, validation and process supervision.

use std::fmt;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RuntimeError {
    Geometry(String),
    InvalidRequest(String),
    MissingDependency {
        name: String,
    },
    InvalidExecutable {
        slot: usize,
        path: PathBuf,
    },
    MissingWorkingDirectory {
        slot: usize,
        path: PathBuf,
    },
    StaleDevicePath {
        slot: Option<usize>,
        role: &'static str,
        path: PathBuf,
    },
    SpawnFailed {
        slot: usize,
        message: String,
    },
    StopFailed {
        slot: usize,
        message: String,
    },
    Io {
        context: String,
        message: String,
    },
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RuntimeError::Geometry(message) => write!(f, "invalid runtime geometry: {message}"),
            RuntimeError::InvalidRequest(message) => {
                write!(f, "invalid session request: {message}")
            }
            RuntimeError::MissingDependency { name } => {
                write!(f, "missing runtime dependency: {name}")
            }
            RuntimeError::InvalidExecutable { slot, path } => write!(
                f,
                "slot {slot} executable is missing or not executable: {}",
                path.display()
            ),
            RuntimeError::MissingWorkingDirectory { slot, path } => write!(
                f,
                "slot {slot} working directory is missing: {}",
                path.display()
            ),
            RuntimeError::StaleDevicePath { slot, role, path } => match slot {
                Some(slot) => write!(f, "slot {slot} stale {role} path: {}", path.display()),
                None => write!(f, "stale {role} path: {}", path.display()),
            },
            RuntimeError::SpawnFailed { slot, message } => {
                write!(f, "slot {slot} failed to spawn: {message}")
            }
            RuntimeError::StopFailed { slot, message } => {
                write!(f, "slot {slot} failed to stop: {message}")
            }
            RuntimeError::Io { context, message } => write!(f, "{context}: {message}"),
        }
    }
}

impl std::error::Error for RuntimeError {}
