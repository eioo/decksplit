//! App-owned state and deterministic fixture actions.
//!
//! All real decisions (validation, bindings, geometry) live in `decksplit-core`; this layer only
//! holds Rune text-edit state, transient overlay state and the fixture event log.

use decksplit_core::geometry::LayoutChoice;
use decksplit_core::{LobbyState, Player, PlayerControllerStatus, SessionState, fixtures};
use rune::{LiveRegion, TextEdit, Tx};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overlay {
    PackPicker,
    Assignment,
    Settings,
    Logs,
    About,
}

pub struct State {
    pub lobby: LobbyState,
    pub server_input: TextEdit,
    pub overlay: Option<Overlay>,
    pub modal_error: Option<String>,
    pub layout_error: Option<String>,
    pub events: Vec<String>,
}

impl Default for State {
    fn default() -> Self {
        let lobby = fixtures::lobby();
        let server_input = TextEdit::new(&lobby.server);
        Self {
            lobby,
            server_input,
            overlay: None,
            modal_error: None,
            layout_error: None,
            events: vec![
                "Fixture lobby initialized — deterministic data; no Prism, game or controller access."
                    .into(),
            ],
        }
    }
}

impl State {
    pub fn log(&mut self, message: impl Into<String>) {
        self.events.push(message.into());
        if self.events.len() > 80 {
            self.events.remove(0);
        }
    }

    pub fn open_overlay(&mut self, overlay: Overlay) {
        self.modal_error = None;
        self.overlay = Some(overlay);
    }

    pub fn close_overlay(&mut self, tx: &mut Tx) {
        if matches!(self.overlay, Some(Overlay::Assignment)) {
            self.lobby.cancel_assignment();
        }
        self.overlay = None;
        self.modal_error = None;
        tx.instant();
    }

    pub fn open_assignment(&mut self, player_id: &str) -> bool {
        if self.lobby.begin_assignment(player_id) {
            self.modal_error = None;
            self.overlay = Some(Overlay::Assignment);
            true
        } else {
            false
        }
    }

    pub fn cancel_assignment(&mut self, tx: &mut Tx) {
        self.lobby.cancel_assignment();
        self.overlay = None;
        self.modal_error = None;
        self.log("Controller assignment cancelled");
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
            }
            Err(message) => {
                self.modal_error = Some(message.clone());
                tx.announce(message, LiveRegion::Assertive);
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
        self.lobby.players.push(Player {
            id: format!("player-extra-{n}"),
            display_name: format!("Player {n}"),
            alias: format!("Player{n}"),
        });
        self.lobby.last_validation = None;
        self.log(format!(
            "Added fixture player Player {n} — assign a controller to include them"
        ));
    }

    pub fn sync_server(&mut self) {
        let text = self.server_input.text.clone();
        self.lobby.set_server(text);
    }

    pub fn clear_server(&mut self) {
        self.server_input.replace_text("");
        self.sync_server();
        self.log("Server cleared — manual LAN (no forced server)");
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
            tx.focus("pack-trigger", true);
            tx.instant();
        } else {
            self.modal_error = Some(format!("Unknown pack ID: {pack_id}"));
        }
    }

    pub fn load_sample_catalog(&mut self) {
        let base = fixtures::lobby();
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
            }
            SessionState::SimulatedFailed { message } => {
                let message = message.clone();
                self.log(format!("Play requested — {message}"));
                tx.announce(
                    "Simulated launch failed. No game was launched.",
                    LiveRegion::Assertive,
                );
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
        tx.instant();
    }

    /// Fixture-only retry: clears the one-shot simulated failure, then runs Play again.
    pub fn retry_after_failure(&mut self, tx: &mut Tx) {
        self.lobby.stop_session();
        self.lobby.simulate_failure = false;
        self.log("Retrying simulated session — simulated failure cleared");
        self.play_fixture(tx);
    }

    pub fn reset_fixture(&mut self, tx: &mut Tx) {
        *self = State::default();
        tx.instant();
    }
}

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
