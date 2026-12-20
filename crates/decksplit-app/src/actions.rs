//! Deterministic fixture actions. None of these touch real processes, devices, files or networks.

use decksplit_core::geometry::LayoutChoice;
use decksplit_core::{ServerDraft, SessionState};
use rune::{LiveRegion, Tx};

use crate::model::{DetailsView, Overlay, State};

impl State {
    pub(super) fn current_details_player(&self) -> Option<String> {
        match &self.overlay {
            Some(Overlay::PlayerDetails { player_id, .. }) => Some(player_id.clone()),
            _ => None,
        }
    }

    pub fn open_assignment_for_player(&mut self, player_id: &str) -> bool {
        if self.lobby.begin_assignment(player_id) {
            self.modal_error = None;
            self.overlay = Some(Overlay::PlayerDetails {
                player_id: player_id.to_owned(),
                view: DetailsView::Assign,
            });
            true
        } else {
            false
        }
    }

    pub fn start_assign_in_details(&mut self, tx: &mut Tx) {
        let Some(player_id) = self.current_details_player() else {
            return;
        };
        if self.lobby.begin_assignment(&player_id) {
            self.modal_error = None;
            self.overlay = Some(Overlay::PlayerDetails {
                player_id: player_id.clone(),
                view: DetailsView::Assign,
            });
            tx.focus("dialog.player_details.capture:evdev-deck", true);
            tx.instant();
        }
    }

    pub fn cancel_assignment_subview(&mut self, tx: &mut Tx) {
        let Some(player_id) = self.current_details_player() else {
            return;
        };
        self.lobby.cancel_assignment();
        self.overlay = Some(Overlay::PlayerDetails {
            player_id,
            view: DetailsView::Main,
        });
        self.modal_error = None;
        self.log("Controller assignment cancelled");
        tx.focus("dialog.player_details.assign", true);
        tx.instant();
    }

    /// Fixture stand-in for a deliberate button press on one connected controller.
    pub fn capture_controller(&mut self, live_id: &str, tx: &mut Tx) {
        let controller_name = self
            .lobby
            .controllers
            .iter()
            .find(|c| c.live_id == live_id)
            .map(|c| c.name.clone());
        let player_name = self.lobby.assignment.as_ref().and_then(|flow| {
            self.lobby
                .players
                .iter()
                .find(|p| p.id == flow.player_id)
                .map(|p| p.display_name.clone())
        });
        if self.lobby.capture_fixture_press(live_id) {
            self.modal_error = None;
            if let (Some(controller), Some(player)) = (controller_name, player_name) {
                self.log(format!(
                    "Fixture button press captured: {controller} for {player} (simulated input event)"
                ));
            }
            tx.focus("dialog.player_details.confirm", true);
            tx.announce(
                "Controller captured. Confirm to assign.",
                LiveRegion::Polite,
            );
        }
    }

    pub fn confirm_assignment(&mut self, allow_reassign: bool, tx: &mut Tx) {
        let Some(flow) = self.lobby.assignment.as_ref() else {
            self.modal_error = Some("No assignment in progress".into());
            return;
        };
        let player_name = self
            .lobby
            .players
            .iter()
            .find(|p| p.id == flow.player_id)
            .map(|p| p.display_name.clone())
            .unwrap_or_else(|| "Player".into());
        let controller_name = flow
            .captured
            .as_ref()
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "controller".into());
        let persistent = flow.captured.as_ref().is_some_and(|c| c.persistent);
        match self.lobby.confirm_assignment(allow_reassign) {
            Ok(()) => {
                self.overlay = None;
                self.modal_error = None;
                let scope = if persistent {
                    "remembered"
                } else {
                    "this session only"
                };
                self.log(format!(
                    "Assigned {controller_name} to {player_name} ({scope})"
                ));
                tx.announce(
                    format!("Assigned {controller_name} to {player_name}"),
                    LiveRegion::Polite,
                );
                let opener = self.opener.clone();
                tx.focus(opener, true);
            }
            Err(message) => {
                self.modal_error = Some(message.clone());
                tx.announce(message, LiveRegion::Assertive);
                tx.focus("dialog.player_details.confirm", true);
                tx.instant();
            }
        }
    }

    pub fn unassign_player(&mut self, player_id: &str) {
        let player_name = self
            .lobby
            .players
            .iter()
            .find(|p| p.id == player_id)
            .map(|p| p.display_name.clone())
            .unwrap_or_else(|| "Player".into());
        self.lobby.unassign_player(player_id);
        self.log(format!("Removed controller assignment for {player_name}"));
    }

    pub fn add_fixture_player(&mut self) {
        if self.lobby.players.len() >= 4 {
            self.log("Cannot add player: four local players is the current limit");
            return;
        }
        let mut n = self.lobby.players.len() + 1;
        while self
            .lobby
            .players
            .iter()
            .any(|p| p.id == format!("player-extra-{n}") || p.alias == format!("Player{n}"))
        {
            n += 1;
        }
        let id = format!("player-extra-{n}");
        match self
            .lobby
            .add_player(id.clone(), format!("Player {n}"), format!("Player{n}"))
        {
            Ok(()) => {
                self.palette.ensure(&id);
                self.log(format!(
                    "Added fixture player Player {n} — assign a controller to include them"
                ));
            }
            Err(message) => self.log(format!("Cannot add player: {message}")),
        }
    }

    pub fn choose_pack(&mut self, pack_id: &str, tx: &mut Tx) {
        let name = self
            .lobby
            .packs
            .iter()
            .find(|p| p.id == pack_id)
            .map(|p| p.name.clone());
        if self.lobby.select_pack(pack_id) {
            if let Some(name) = name {
                self.log(format!("Selected pack {name} by stable ID {pack_id}"));
            }
            self.overlay = None;
            self.modal_error = None;
            tx.focus("pack.change", true);
            tx.instant();
        } else {
            self.modal_error = Some(format!("Unknown pack ID: {pack_id}"));
        }
    }

    pub fn load_sample_catalog(&mut self) {
        let base = decksplit_core::fixtures::lobby();
        self.lobby.packs = base.packs;
        let still_valid = self
            .lobby
            .selected_pack
            .as_deref()
            .is_some_and(|id| self.lobby.packs.iter().any(|p| p.id == id));
        if !still_valid {
            self.lobby.selected_pack = self.lobby.packs.first().map(|p| p.id.clone());
        }
        self.lobby.last_validation = None;
        self.log("Loaded sample fixture catalog (3 base instances)");
    }

    pub fn select_layout(&mut self, layout: LayoutChoice) {
        match self.lobby.select_layout(layout) {
            Ok(()) => {
                self.layout_error = None;
                self.log(format!("Layout set to {}", layout.label()));
            }
            Err(reason) => {
                self.layout_error = Some(reason.to_string());
                self.log(format!("Layout rejected: {reason}"));
            }
        }
    }

    fn first_swap_target(&self, player_id: &str) -> Option<String> {
        self.lobby
            .active_slots()
            .into_iter()
            .find(|slot| slot.player_id != player_id)
            .map(|slot| slot.player_id)
    }

    pub fn start_swap_in_details(&mut self, tx: &mut Tx) {
        let Some(player_id) = self.current_details_player() else {
            return;
        };
        let target = self.first_swap_target(&player_id);
        self.modal_error = None;
        self.overlay = Some(Overlay::PlayerDetails {
            player_id,
            view: DetailsView::Swap,
        });
        if let Some(target) = target {
            tx.focus(format!("dialog.player_details.swap_target:{target}"), true);
        }
        tx.instant();
    }

    pub fn pick_swap_target(&mut self, target_id: &str, tx: &mut Tx) {
        let Some(player_id) = self.current_details_player() else {
            return;
        };
        self.modal_error = None;
        self.overlay = Some(Overlay::PlayerDetails {
            player_id,
            view: DetailsView::SwapConfirm {
                target_id: target_id.to_owned(),
            },
        });
        tx.focus("dialog.player_details.swap_confirm", true);
        tx.instant();
    }

    pub fn back_to_swap_list(&mut self, tx: &mut Tx) {
        let Some(player_id) = self.current_details_player() else {
            return;
        };
        let target = self.first_swap_target(&player_id);
        self.modal_error = None;
        self.overlay = Some(Overlay::PlayerDetails {
            player_id,
            view: DetailsView::Swap,
        });
        if let Some(target) = target {
            tx.focus(format!("dialog.player_details.swap_target:{target}"), true);
        }
        tx.instant();
    }

    pub fn confirm_swap(&mut self, target_id: &str, tx: &mut Tx) {
        let Some(player_id) = self.current_details_player() else {
            return;
        };
        let names = (
            self.lobby
                .players
                .iter()
                .find(|p| p.id == player_id)
                .map(|p| p.display_name.clone()),
            self.lobby
                .players
                .iter()
                .find(|p| p.id == target_id)
                .map(|p| p.display_name.clone()),
        );
        match self.lobby.swap_positions(&player_id, target_id) {
            Ok(()) => {
                self.modal_error = None;
                self.overlay = None;
                if let (Some(a), Some(b)) = names {
                    self.log(format!(
                        "Swapped screen positions: {a} ↔ {b} (controllers unchanged)"
                    ));
                }
                let opener = self.opener.clone();
                tx.focus(opener, true);
                tx.announce("Screen positions swapped.", LiveRegion::Polite);
                tx.instant();
            }
            Err(message) => {
                self.modal_error = Some(message.clone());
                tx.announce(message, LiveRegion::Assertive);
            }
        }
    }

    pub fn apply_connection(&mut self, tx: &mut Tx) {
        let mut draft = ServerDraft::new("");
        draft.edit(self.server_input.text.clone());
        match draft.applied_value() {
            Ok(value) => {
                let was_lan = value.is_empty();
                self.lobby.set_server(value.clone());
                if was_lan {
                    self.log("Server cleared — manual LAN (no forced server)");
                } else {
                    self.log(format!("Server set to {value} (fixture preference only)"));
                }
                self.overlay = None;
                self.modal_error = None;
                tx.focus("connection.open", true);
                tx.instant();
            }
            Err(message) => {
                self.modal_error = Some(message.clone());
                tx.announce(message, LiveRegion::Assertive);
            }
        }
    }

    pub fn connection_draft_changed(&mut self, tx: &mut Tx) {
        if self.modal_error.is_some() {
            self.modal_error = None;
        }
        tx.instant();
    }

    pub fn play_fixture(&mut self, tx: &mut Tx) {
        let validation = self.lobby.play_fixture();
        let blockers = validation.blockers.len();
        let warnings = validation.warnings.len();
        match &self.lobby.session {
            SessionState::SimulatedRunning { slots, summary, .. } => {
                self.log(format!(
                    "Play requested — FIXTURE SIMULATION started for {slots} slot(s): {summary}"
                ));
                tx.announce(
                    "Simulated session started. No game was launched.",
                    LiveRegion::Polite,
                );
                tx.focus("stop-session", true);
            }
            SessionState::SimulatedFailed { message } => {
                let message = message.clone();
                self.log(format!("Play requested — {message}"));
                tx.announce(
                    "Simulated launch failed. No game was launched.",
                    LiveRegion::Assertive,
                );
                tx.focus("retry-session", true);
            }
            SessionState::Idle => {
                let first = validation
                    .blockers
                    .first()
                    .cloned()
                    .unwrap_or_else(|| "unknown blocker".into());
                self.log(format!(
                    "Play blocked by {blockers} validation blocker(s), {warnings} warning(s): {first}"
                ));
                tx.announce(format!("Play blocked: {first}"), LiveRegion::Assertive);
            }
        }
    }

    pub fn stop_session(&mut self, tx: &mut Tx) {
        self.lobby.stop_session();
        self.log("Left simulated session — returned to lobby");
        tx.focus_when_shown("play", true);
        tx.instant();
    }

    pub fn retry_after_failure(&mut self, tx: &mut Tx) {
        self.lobby.stop_session();
        self.lobby.simulate_failure = false;
        self.log("Retrying simulated session — simulated failure cleared");
        self.play_fixture(tx);
    }

    pub fn reset_fixture(&mut self, tx: &mut Tx) {
        *self = State::default();
        self.initial_focus_pending = false;
        tx.focus_when_shown("player.card:player-kalle", true);
        tx.instant();
    }

    pub fn toggle_simulate_failure(&mut self) {
        self.lobby.simulate_failure = !self.lobby.simulate_failure;
        let state = if self.lobby.simulate_failure {
            "enabled"
        } else {
            "disabled"
        };
        self.log(format!("Fixture launch failure simulation {state}"));
    }

    pub fn clear_server_draft(&mut self, tx: &mut Tx) {
        self.server_input.replace_text("");
        self.modal_error = None;
        tx.instant();
    }

    pub fn reconnect_fixture_controllers(&mut self, tx: &mut Tx) {
        let changed = self.lobby.reconnect_controllers();
        if changed > 0 {
            self.log(format!(
                "Fixture hotplug: {changed} offline controller(s) reconnected"
            ));
        } else {
            self.log("Fixture hotplug: no offline controllers to reconnect");
        }
        tx.instant();
    }
}
