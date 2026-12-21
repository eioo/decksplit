//! Assignment capture and confirmation for the pure lobby reducer.

use crate::lobby::LobbyState;
use crate::model::{
    AssignmentFlow, CaptureCandidate, ControllerBinding, PlayerControllerStatus, QuickAssignment,
};

impl LobbyState {
    pub fn begin_assignment(&mut self, player_id: &str) -> bool {
        if !self.players.iter().any(|p| p.id == player_id) {
            return false;
        }
        self.assignment = Some(AssignmentFlow {
            player_id: player_id.to_owned(),
            captured: None,
            notice: None,
        });
        true
    }

    pub fn cancel_assignment(&mut self) {
        self.assignment = None;
    }

    /// Fixture stand-in for a deliberate button press on one controller.
    pub fn capture_fixture_press(&mut self, live_id: &str) -> bool {
        let Some(flow) = self.assignment.as_mut() else {
            return false;
        };
        let Some(controller) = self.controllers.iter().find(|c| c.live_id == live_id) else {
            return false;
        };
        if !controller.connected {
            return false;
        }
        let (key, persistent) = Self::binding_key(controller);
        let conflict_player = self
            .bindings
            .iter()
            .find(|b| b.key == key && b.persistent == persistent && b.player_id != flow.player_id)
            .and_then(|b| {
                self.players
                    .iter()
                    .find(|p| p.id == b.player_id)
                    .map(|p| p.display_name.clone())
            });
        flow.captured = Some(CaptureCandidate {
            live_id: controller.live_id.clone(),
            name: controller.name.clone(),
            identity_kind: controller.identity_kind.clone(),
            persistent,
            conflict_player,
        });
        flow.notice = None;
        true
    }

    pub fn confirm_assignment(&mut self, allow_reassign: bool) -> Result<(), String> {
        let Some(flow) = self.assignment.as_ref() else {
            return Err("No assignment in progress".into());
        };
        let Some(candidate) = flow.captured.as_ref() else {
            return Err("Press a button on a controller first".into());
        };
        if !allow_reassign && let Some(other) = &candidate.conflict_player {
            return Err(format!(
                "Controller is already assigned to {other}. Confirm to move it."
            ));
        }
        let player_id = flow.player_id.clone();
        let live_id = candidate.live_id.clone();
        let controller = self
            .controllers
            .iter()
            .find(|c| c.live_id == live_id)
            .cloned()
            .ok_or_else(|| "Controller disappeared".to_string())?;
        let (key, persistent) = Self::binding_key(&controller);
        // One controller per player: an intentional assignment replaces the player's old link.
        self.bindings.retain(|b| b.player_id != player_id);
        // One player per controller: if reassigning, remove the previous owner's link.
        self.bindings
            .retain(|b| !(b.key == key && b.persistent == persistent));
        self.bindings.push(ControllerBinding {
            key,
            player_id,
            persistent,
            label: controller.name.clone(),
        });
        self.assignment = None;
        self.last_validation = None;
        Ok(())
    }

    pub fn unassign_player(&mut self, player_id: &str) {
        self.bindings.retain(|b| b.player_id != player_id);
        self.last_validation = None;
    }

    /// One-press Start assignment: bind a connected, currently unowned controller to the first
    /// player who has no connected controller (in player-list order). Existing stale bindings for
    /// that player are replaced; conflicted players are never auto-assigned.
    pub fn quick_assign_first_available(&mut self, live_id: &str) -> Option<QuickAssignment> {
        let controller = self
            .controllers
            .iter()
            .find(|controller| controller.live_id == live_id && controller.connected)?
            .clone();
        let (key, persistent) = Self::binding_key(&controller);
        if self
            .bindings
            .iter()
            .any(|binding| binding.key == key && binding.persistent == persistent)
        {
            return None;
        }
        let player = self
            .players
            .iter()
            .find(|player| {
                matches!(
                    self.player_controller_status(&player.id),
                    PlayerControllerStatus::Unassigned
                        | PlayerControllerStatus::Disconnected { .. }
                )
            })?
            .clone();
        // One controller per player and one player per controller.
        self.bindings
            .retain(|binding| binding.player_id != player.id);
        self.bindings
            .retain(|binding| !(binding.key == key && binding.persistent == persistent));
        self.bindings.push(ControllerBinding {
            key,
            player_id: player.id.clone(),
            persistent,
            label: controller.name.clone(),
        });
        self.last_validation = None;
        Some(QuickAssignment {
            player_id: player.id,
            display_name: player.display_name,
            controller_name: controller.name,
            persistent,
        })
    }
}
