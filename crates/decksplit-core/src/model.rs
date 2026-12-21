//! Domain types for the pure DeckSplit fixture lobby.

use serde::Deserialize;

use crate::geometry::LayoutChoice;

pub(crate) fn default_started() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct BasePack {
    pub id: String,
    pub name: String,
    pub minecraft: String,
    pub loader: String,
    pub controlify: Option<bool>,
    #[serde(default = "default_started")]
    pub started: bool,
}

impl BasePack {
    pub fn subtitle(&self) -> String {
        format!("{} · {}", self.minecraft, self.loader)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Player {
    pub id: String,
    pub display_name: String,
    pub alias: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Controller {
    pub live_id: String,
    pub name: String,
    /// Human-readable evidence kind; never a raw serial in normal UI.
    pub identity_kind: String,
    /// Opaque stable fingerprint, or None when the device has no reliable identity.
    pub identity_key: Option<String>,
    pub connected: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ControllerBinding {
    pub key: String,
    pub player_id: String,
    pub persistent: bool,
    /// Friendly controller label remembered for disconnected diagnostics; never a raw ID.
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlayerControllerStatus {
    Unassigned,
    /// Connected and bound through a persistent, reliable identity.
    Remembered {
        controller: Controller,
    },
    /// Bound deliberately by button press for this session only.
    SessionOnly {
        controller: Controller,
    },
    /// Previously bound persistent identity is not currently connected.
    Disconnected {
        name: String,
        identity_kind: String,
    },
    /// Duplicate or conflicting stored binding; never silently shared.
    Conflict {
        detail: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerRow {
    pub player: Player,
    pub status: PlayerControllerStatus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptureCandidate {
    pub live_id: String,
    pub name: String,
    pub identity_kind: String,
    pub persistent: bool,
    /// Some(player display name) if another player currently owns this controller.
    pub conflict_player: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssignmentFlow {
    pub player_id: String,
    pub captured: Option<CaptureCandidate>,
    pub notice: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionState {
    Idle,
    /// Fixture-only simulation. Never launches a game.
    SimulatedRunning {
        slots: usize,
        layout: LayoutChoice,
        summary: String,
    },
    /// Fixture-only simulated failure.
    SimulatedFailed {
        message: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Validation {
    pub blockers: Vec<String>,
    pub warnings: Vec<String>,
}

impl Validation {
    pub fn is_ready(&self) -> bool {
        self.blockers.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActiveSlot {
    pub player_id: String,
    pub display_name: String,
    pub alias: String,
    pub controller_live_id: String,
    pub controller_name: String,
    pub persistent: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuickAssignment {
    pub player_id: String,
    pub display_name: String,
    pub controller_name: String,
    pub persistent: bool,
}
