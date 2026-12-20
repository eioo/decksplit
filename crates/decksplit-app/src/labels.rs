//! Presentation-only labels and readiness partitioning helpers shared by lobby and dialogs.

use decksplit_core::geometry::LayoutChoice;
use decksplit_core::{LobbyState, PlayerControllerStatus};

use crate::model::State;

pub fn assignment_player_name(state: &State) -> String {
    state
        .lobby
        .assignment
        .as_ref()
        .and_then(|flow| {
            state
                .lobby
                .players
                .iter()
                .find(|p| p.id == flow.player_id)
                .map(|p| p.display_name.clone())
        })
        .unwrap_or_else(|| "Player".into())
}

pub fn controller_owner_name(state: &State, live_id: &str) -> Option<String> {
    let controller = state
        .lobby
        .controllers
        .iter()
        .find(|c| c.live_id == live_id)?;
    state
        .lobby
        .players
        .iter()
        .find(|p| match state.lobby.player_controller_status(&p.id) {
            PlayerControllerStatus::Remembered { controller: c }
            | PlayerControllerStatus::SessionOnly { controller: c } => {
                c.live_id == controller.live_id
            }
            _ => false,
        })
        .map(|p| p.display_name.clone())
}

pub fn status_label(status: &PlayerControllerStatus) -> (&'static str, &'static str) {
    match status {
        PlayerControllerStatus::Unassigned => ("Waiting for controller", "No controller"),
        PlayerControllerStatus::Remembered { .. } => ("Connected", "Remembered controller"),
        PlayerControllerStatus::SessionOnly { .. } => {
            ("Connected · session only", "Session-only controller")
        }
        PlayerControllerStatus::Disconnected { .. } => ("Disconnected", "Controller offline"),
        PlayerControllerStatus::Conflict { .. } => ("Needs attention", "Controller conflict"),
    }
}

pub fn controller_name(status: &PlayerControllerStatus) -> String {
    match status {
        PlayerControllerStatus::Unassigned => "No controller assigned".into(),
        PlayerControllerStatus::Remembered { controller }
        | PlayerControllerStatus::SessionOnly { controller } => controller.name.clone(),
        PlayerControllerStatus::Disconnected { name, .. } => name.clone(),
        PlayerControllerStatus::Conflict { .. } => "Conflicting controller binding".into(),
    }
}

pub fn is_resolved_duplicate_warning(warning: &str) -> bool {
    warning.starts_with("Pack name matches another instance; using stable ID ")
}

pub fn resolved_layout_label(layout: LayoutChoice, slots: usize) -> String {
    let effective = slots.max(1);
    let resolved = layout.resolve(effective);
    match (layout, effective, resolved) {
        (LayoutChoice::Automatic, 4, _) => "Automatic · 2×2 grid".into(),
        (LayoutChoice::Automatic, 3, _) => "Automatic · large left, two stacked right".into(),
        (LayoutChoice::Automatic, _, _) => format!("Automatic · {}", resolved.label()),
        (_, _, _) => resolved.label().to_string(),
    }
}

pub fn fatal_validation_summary(lobby: &LobbyState) -> (Vec<String>, Vec<String>, Vec<String>) {
    let validation = lobby.validate();
    let mut warnings = Vec::new();
    let mut diagnostics = Vec::new();
    for warning in validation.warnings {
        if is_resolved_duplicate_warning(&warning) {
            diagnostics.push(warning);
        } else {
            warnings.push(warning);
        }
    }
    (validation.blockers, warnings, diagnostics)
}
