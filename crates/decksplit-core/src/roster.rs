//! Pure roster actions: swapping output positions without touching identity or bindings, and
//! deterministic fixture controller reconnect helpers.

use crate::lobby::LobbyState;

impl LobbyState {
    /// Swap the output positions of two active players.
    ///
    /// Only the player order changes (which maps onto active slot rectangles); player IDs,
    /// display names, aliases and controller bindings stay attached to each player. Inactive or
    /// unknown players are rejected so a swap never creates a phantom slot.
    pub fn swap_positions(&mut self, player_a: &str, player_b: &str) -> Result<(), String> {
        if player_a == player_b {
            return Err("Choose a different player to swap with.".into());
        }
        let active = self.active_slots();
        if !active.iter().any(|slot| slot.player_id == player_a)
            || !active.iter().any(|slot| slot.player_id == player_b)
        {
            return Err("Only active players with controllers can swap screen positions.".into());
        }
        let index_a = self
            .players
            .iter()
            .position(|player| player.id == player_a)
            .ok_or_else(|| "Player is no longer in the lobby.".to_string())?;
        let index_b = self
            .players
            .iter()
            .position(|player| player.id == player_b)
            .ok_or_else(|| "Player is no longer in the lobby.".to_string())?;
        self.players.swap(index_a, index_b);
        self.last_validation = None;
        Ok(())
    }

    /// Output position (1-based) of an active player, if they currently occupy a slot.
    pub fn active_position(&self, player_id: &str) -> Option<usize> {
        self.active_slots()
            .iter()
            .position(|slot| slot.player_id == player_id)
            .map(|index| index + 1)
    }

    /// Deterministic fixture hotplug stand-in. Never touches real devices.
    pub fn set_controller_connected(&mut self, live_id: &str, connected: bool) -> bool {
        let Some(controller) = self
            .controllers
            .iter_mut()
            .find(|controller| controller.live_id == live_id)
        else {
            return false;
        };
        controller.connected = connected;
        self.last_validation = None;
        true
    }

    /// Reconnect every fixture controller; returns how many changed from offline to online.
    pub fn reconnect_controllers(&mut self) -> usize {
        let mut changed = 0;
        for controller in &mut self.controllers {
            if !controller.connected {
                controller.connected = true;
                changed += 1;
            }
        }
        if changed > 0 {
            self.last_validation = None;
        }
        changed
    }

    /// Add a player while enforcing the 4-player fixture limit and stable palette entry.
    pub fn add_player(
        &mut self,
        id: String,
        display_name: String,
        alias: String,
    ) -> Result<(), String> {
        if self.players.len() >= 4 {
            return Err("Four local players is the current limit.".into());
        }
        if self.players.iter().any(|p| p.id == id) {
            return Err("A player with this ID already exists.".into());
        }
        if self
            .players
            .iter()
            .any(|p| p.alias.eq_ignore_ascii_case(&alias))
        {
            return Err("That offline alias is already used in this lobby.".into());
        }
        self.players.push(crate::model::Player {
            id,
            display_name,
            alias,
        });
        self.last_validation = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::{LayoutChoice, PlayerControllerStatus, fixtures};

    #[test]
    fn swapping_changes_order_only() {
        let mut state = fixtures::lobby();
        let before_players = state.players.clone();
        let before_bindings = state.bindings.clone();
        assert_eq!(state.active_slots()[0].player_id, "player-kalle");
        assert_eq!(state.active_slots()[1].player_id, "player-alina");

        state
            .swap_positions("player-kalle", "player-alina")
            .expect("both players are active");
        assert_eq!(state.active_slots()[0].player_id, "player-alina");
        assert_eq!(state.active_slots()[1].player_id, "player-kalle");
        assert_eq!(state.bindings, before_bindings);
        assert_eq!(state.active_position("player-alina"), Some(1));
        assert_eq!(state.active_position("player-kalle"), Some(2));
        // Same set of players and aliases, each identity intact.
        assert_eq!(state.players.len(), before_players.len());
        for identity in &before_players {
            let now = state
                .players
                .iter()
                .find(|p| p.id == identity.id)
                .expect("surviving player");
            assert_eq!(now.display_name, identity.display_name);
            assert_eq!(now.alias, identity.alias);
        }
        assert!(matches!(
            state.player_controller_status("player-kalle"),
            PlayerControllerStatus::Remembered { controller }
                if controller.name == "Steam Deck Controller"
        ));
        assert!(matches!(
            state.player_controller_status("player-alina"),
            PlayerControllerStatus::Remembered { controller }
                if controller.name == "Xbox Wireless Controller"
        ));
        assert_eq!(state.layout.resolve(2), LayoutChoice::TopBottom);
    }

    #[test]
    fn swapping_rejects_inactive_or_self() {
        let mut state = fixtures::lobby();
        let before: Vec<_> = state.players.iter().map(|p| p.id.clone()).collect();
        assert!(
            state
                .swap_positions("player-kalle", "player-kalle")
                .is_err()
        );
        assert!(
            state
                .swap_positions("player-kalle", "missing-player")
                .is_err()
        );
        assert!(state.set_controller_connected("evdev-xbox", false));
        assert!(
            state
                .swap_positions("player-kalle", "player-alina")
                .is_err()
        );
        let after: Vec<_> = state.players.iter().map(|p| p.id.clone()).collect();
        assert_eq!(before, after);
        assert_eq!(state.reconnect_controllers(), 1);
        assert_eq!(state.active_slot_count(), 2);
    }

    #[test]
    fn add_player_enforces_limit_and_unique_alias() {
        let mut state = fixtures::lobby();
        assert!(
            state
                .add_player("player-x".into(), "X".into(), "kalle".into())
                .is_err()
        );
        assert!(
            state
                .add_player("player-mika".into(), "Mika".into(), "Mika".into())
                .is_ok()
        );
        assert_eq!(state.players.len(), 3);
    }
}
