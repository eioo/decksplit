//! Controller matching confidence helpers shared by core, persistence and UI.

use crate::lobby::LobbyState;
use crate::model::{PlayerControllerStatus, PlayerRow};

/// Confidence/evidence class for a player's current controller link.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchConfidence {
    /// Strong persistent evidence (serial or stable platform unique identity).
    Reliable,
    /// Explicit lower-confidence port/model fallback remembered with warning.
    PortFallback,
    /// Deliberately captured for this session only (no reliable identity).
    SessionOnly,
    /// No reliable identity; requires deliberate button press.
    Ambiguous,
    /// Duplicate/conflicting stored or connected identity; never silently shared.
    Conflict,
    /// Remembered controller is not currently connected.
    Disconnected,
    NoController,
}

/// Build the canonical core/prefs binding key from persisted evidence fields.
pub fn binding_key(kind: &str, fingerprint: &str) -> String {
    if fingerprint.starts_with(&format!("{kind}:")) {
        fingerprint.to_string()
    } else {
        format!("{kind}:{fingerprint}")
    }
}

/// Split a canonical binding key into `(kind, fingerprint)` for native preferences.
pub fn split_binding_key(key: &str) -> (&str, &str) {
    key.split_once(':').unwrap_or(("serial", key))
}

impl LobbyState {
    /// Confidence class for presentation, diagnostics and matching tests.
    pub fn player_match_confidence(&self, player_id: &str) -> MatchConfidence {
        match self.player_controller_status(player_id) {
            PlayerControllerStatus::Remembered { controller } => {
                let kind = match &controller.identity_key {
                    Some(key) => split_binding_key(key).0,
                    None => "model",
                };
                if kind == "port" {
                    MatchConfidence::PortFallback
                } else {
                    MatchConfidence::Reliable
                }
            }
            PlayerControllerStatus::SessionOnly { .. } => MatchConfidence::SessionOnly,
            PlayerControllerStatus::Conflict { .. } => MatchConfidence::Conflict,
            PlayerControllerStatus::Disconnected { .. } => MatchConfidence::Disconnected,
            PlayerControllerStatus::Unassigned => {
                if self.ambiguous_controllers().is_empty() {
                    MatchConfidence::NoController
                } else {
                    MatchConfidence::Ambiguous
                }
            }
        }
    }

    /// Rows that need attention because an identity is ambiguous or conflicting.
    pub fn match_attention_rows(&self) -> Vec<PlayerRow> {
        self.player_rows()
            .into_iter()
            .filter(|row| {
                matches!(
                    self.player_match_confidence(&row.player.id),
                    MatchConfidence::Ambiguous | MatchConfidence::Conflict
                )
            })
            .collect()
    }
}
