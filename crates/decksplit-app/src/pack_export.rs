//! Background `.mrpack` export through the maintained bridge plus its UI state.

use std::path::Path;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;

use rune::{LiveRegion, Tx, Waker};

use crate::catalog::CatalogMode;
use crate::model::State;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum PackExportState {
    #[default]
    Idle,
    Exporting {
        pack_id: String,
        pack_name: String,
    },
    Exported {
        pack_id: String,
        pack_name: String,
        path: String,
        source: String,
    },
    Failed {
        pack_id: String,
        pack_name: String,
        message: String,
    },
}

impl PackExportState {
    pub fn is_exporting(&self) -> bool {
        matches!(self, Self::Exporting { .. })
    }
}

pub fn export_source_label(source: &str) -> &'static str {
    match source {
        "prism-cache" => "original cached Modrinth .mrpack",
        "rebuilt" => "rebuilt from Prism instance files",
        "generated" => "generated from Prism instance metadata",
        _ => "exported .mrpack",
    }
}

#[derive(Clone, Debug)]
pub enum PackExportEvent {
    Exported {
        attempt: u64,
        pack_id: String,
        pack_name: String,
        path: String,
        source: String,
    },
    Failed {
        attempt: u64,
        pack_id: String,
        pack_name: String,
        message: String,
    },
}

#[derive(Default)]
pub struct PackExportUi {
    pub state: PackExportState,
    pub attempt: u64,
    pub inbox: Arc<Mutex<Vec<PackExportEvent>>>,
    pub waker: Option<Waker>,
}

pub fn setup_pack_export(state: &mut State, waker: Waker) {
    state.pack_export.waker = Some(waker);
}

pub fn poll_pack_export(s: &mut State, tx: &mut Tx) -> bool {
    let events: Vec<PackExportEvent> = match s.pack_export.inbox.lock() {
        Ok(mut guard) => std::mem::take(&mut *guard),
        Err(_) => return false,
    };
    let mut changed = false;
    for event in events {
        match event {
            PackExportEvent::Exported {
                attempt,
                pack_id,
                pack_name,
                path,
                source,
            } => {
                if attempt != s.pack_export.attempt {
                    continue;
                }
                s.pack_export.state = PackExportState::Exported {
                    pack_id,
                    pack_name: pack_name.clone(),
                    path: path.clone(),
                    source: source.clone(),
                };
                s.log(format!(
                    "Exported {pack_name} to {path} ({})",
                    export_source_label(&source)
                ));
                tx.announce(
                    format!("Exported {pack_name} as .mrpack"),
                    LiveRegion::Polite,
                );
                changed = true;
            }
            PackExportEvent::Failed {
                attempt,
                pack_id,
                pack_name,
                message,
            } => {
                if attempt != s.pack_export.attempt {
                    continue;
                }
                s.pack_export.state = PackExportState::Failed {
                    pack_id,
                    pack_name: pack_name.clone(),
                    message: message.clone(),
                };
                s.log(format!("Export failed for {pack_name}: {message}"));
                tx.announce(
                    format!("Export failed for {pack_name}: {message}"),
                    LiveRegion::Assertive,
                );
                changed = true;
            }
        }
    }
    changed
}

fn run_export(root: &Path, bridge: &Path, base_id: &str) -> Result<(String, String), String> {
    let output = Command::new("python3")
        .arg(bridge)
        .arg("--root")
        .arg(root)
        .arg("export-mrpack")
        .arg("--base-id")
        .arg(base_id)
        .output()
        .map_err(|error| format!("Cannot start the maintained bridge: {error}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let mut exported = None;
    let mut error_message = None;
    for line in stdout.lines() {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(line.trim()) else {
            continue;
        };
        if value.get("event").and_then(serde_json::Value::as_str) == Some("exported") {
            let path = value
                .get("path")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default();
            let source = value
                .get("source")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("exported");
            if !path.is_empty() {
                exported = Some((path.to_string(), source.to_string()));
            }
        } else if value.get("event").and_then(serde_json::Value::as_str) == Some("error") {
            error_message = value
                .get("message")
                .and_then(serde_json::Value::as_str)
                .map(str::to_string);
        }
    }
    if output.status.success()
        && let Some(result) = exported
    {
        return Ok(result);
    }
    if let Some(message) = error_message {
        return Err(message);
    }
    let detail = stderr
        .lines()
        .rev()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("bridge export failed");
    let detail = detail.strip_prefix("DeckSplit bridge: ").unwrap_or(detail);
    Err(detail.to_string())
}

impl State {
    pub fn export_mrpack_selected(&mut self, tx: &mut Tx) {
        let Some(pack_id) = self.lobby.selected_pack.clone() else {
            self.log("Choose a modpack before exporting .mrpack");
            tx.instant();
            return;
        };
        let pack_name = self
            .lobby
            .selected_pack()
            .map(|pack| pack.name.clone())
            .unwrap_or_else(|| pack_id.clone());
        match self.catalog.mode {
            CatalogMode::Fixture | CatalogMode::Synthetic => {
                self.log(format!(
                    "Export .mrpack is simulated in this preview scene; no file access for {pack_name}"
                ));
                tx.instant();
                return;
            }
            CatalogMode::Live => {}
        }
        if self.pack_export.state.is_exporting() {
            self.log("A .mrpack export is already in progress");
            tx.instant();
            return;
        }
        let fail = |state: &mut State, message: String| {
            state.pack_export.state = PackExportState::Failed {
                pack_id: pack_id.clone(),
                pack_name: pack_name.clone(),
                message: message.clone(),
            };
            state.log(format!("Export failed for {pack_name}: {message}"));
            format!("Export failed for {pack_name}: {message}")
        };
        if !self.catalog.root.is_dir() {
            let message = format!(
                "Managed root folder not found: {}",
                self.catalog.root.display()
            );
            let announced = fail(self, message);
            tx.announce(announced, LiveRegion::Assertive);
            tx.instant();
            return;
        }
        let Some(bridge) = crate::session_runtime::resolve_bridge_script(
            self.session_launch.bridge_script.as_ref(),
        ) else {
            let message = "Maintained bridge script not found (backend/bridge.py)".to_string();
            let announced = fail(self, message);
            tx.announce(announced, LiveRegion::Assertive);
            tx.instant();
            return;
        };
        let Some(waker) = self.pack_export.waker.clone() else {
            let message = "Export worker is not initialized".to_string();
            let announced = fail(self, message);
            tx.announce(announced, LiveRegion::Assertive);
            tx.instant();
            return;
        };
        self.pack_export.attempt = self.pack_export.attempt.wrapping_add(1).max(1);
        let attempt = self.pack_export.attempt;
        self.pack_export.state = PackExportState::Exporting {
            pack_id: pack_id.clone(),
            pack_name: pack_name.clone(),
        };
        let root = self.catalog.root.clone();
        let inbox = Arc::clone(&self.pack_export.inbox);
        let thread_pack_id = pack_id.clone();
        let thread_pack_name = pack_name.clone();
        let spawned = thread::Builder::new()
            .name("decksplit-export".into())
            .spawn(move || {
                let event = match run_export(&root, &bridge, &thread_pack_id) {
                    Ok((path, source)) => PackExportEvent::Exported {
                        attempt,
                        pack_id: thread_pack_id,
                        pack_name: thread_pack_name,
                        path,
                        source,
                    },
                    Err(message) => PackExportEvent::Failed {
                        attempt,
                        pack_id: thread_pack_id,
                        pack_name: thread_pack_name,
                        message,
                    },
                };
                if let Ok(mut guard) = inbox.lock() {
                    guard.push(event);
                }
                waker();
            });
        if let Err(error) = spawned {
            let message = format!("Cannot start export worker: {error}");
            let announced = fail(self, message);
            tx.announce(announced, LiveRegion::Assertive);
            tx.instant();
            return;
        }
        self.log(format!("Exporting {pack_name} to .mrpack…"));
        tx.announce(
            format!("Exporting {pack_name} to .mrpack"),
            LiveRegion::Polite,
        );
        tx.instant();
    }
}
