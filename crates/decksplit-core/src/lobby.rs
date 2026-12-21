//! Pure lobby reducer, controller matching, validation and fixture Play simulation.

use crate::fixtures;
use crate::geometry::{LayoutChoice, SlotRect, compute_layout};
use crate::model::{
    ActiveSlot, AssignmentFlow, BasePack, Controller, ControllerBinding, Player,
    PlayerControllerStatus, PlayerRow, SessionState, Validation,
};
use crate::validation::{validate_alias, validate_server};

#[derive(Clone, Debug)]
pub struct LobbyState {
    pub packs: Vec<BasePack>,
    pub selected_pack: Option<String>,
    pub players: Vec<Player>,
    pub controllers: Vec<Controller>,
    pub bindings: Vec<ControllerBinding>,
    pub layout: LayoutChoice,
    pub server: String,
    pub assignment: Option<AssignmentFlow>,
    pub session: SessionState,
    pub simulate_failure: bool,
    pub last_validation: Option<Validation>,
}

impl LobbyState {
    pub fn from_fixture(raw: fixtures::LobbyFixture) -> Self {
        Self {
            packs: raw
                .packs
                .into_iter()
                .map(|p| BasePack {
                    id: p.id,
                    name: p.name,
                    minecraft: p.minecraft,
                    loader: p.loader,
                    controlify: p.controlify,
                    started: p.started,
                })
                .collect(),
            selected_pack: raw.selected_pack,
            players: raw
                .players
                .into_iter()
                .map(|p| Player {
                    id: p.id,
                    display_name: p.display_name,
                    alias: p.alias,
                })
                .collect(),
            controllers: raw
                .controllers
                .into_iter()
                .map(|c| Controller {
                    live_id: c.live_id,
                    name: c.name,
                    identity_kind: c.identity_kind,
                    identity_key: c.identity_key,
                    connected: c.connected,
                })
                .collect(),
            bindings: raw
                .bindings
                .into_iter()
                .map(|b| ControllerBinding {
                    key: b.key,
                    player_id: b.player_id,
                    persistent: b.persistent,
                    label: b.label,
                })
                .collect(),
            layout: raw.layout,
            server: raw.server,
            assignment: None,
            session: SessionState::Idle,
            simulate_failure: false,
            last_validation: None,
        }
    }

    pub fn selected_pack(&self) -> Option<&BasePack> {
        self.selected_pack
            .as_deref()
            .and_then(|id| self.packs.iter().find(|p| p.id == id))
    }

    pub fn select_pack(&mut self, pack_id: &str) -> bool {
        if self.packs.iter().any(|p| p.id == pack_id) {
            self.selected_pack = Some(pack_id.to_owned());
            self.last_validation = None;
            true
        } else {
            false
        }
    }

    pub fn select_layout(&mut self, layout: LayoutChoice) -> Result<(), &'static str> {
        layout.support(self.active_slot_count())?;
        self.layout = layout;
        Ok(())
    }

    pub fn set_server(&mut self, address: impl Into<String>) {
        self.server = address.into();
        self.last_validation = None;
    }

    pub fn connected_controllers(&self) -> Vec<&Controller> {
        self.controllers.iter().filter(|c| c.connected).collect()
    }

    pub fn unassigned_controllers(&self) -> Vec<&Controller> {
        let assigned_keys: Vec<&str> = self
            .bindings
            .iter()
            .filter(|b| b.persistent)
            .map(|b| b.key.as_str())
            .collect();
        let assigned_live: Vec<&str> = self
            .bindings
            .iter()
            .filter(|b| !b.persistent)
            .map(|b| b.key.strip_prefix("live:").unwrap_or(&b.key))
            .collect();
        self.controllers
            .iter()
            .filter(|c| c.connected)
            .filter(|c| match &c.identity_key {
                Some(k) => !assigned_keys.contains(&k.as_str()),
                None => !assigned_live.contains(&c.live_id.as_str()),
            })
            .collect()
    }

    pub fn ambiguous_controllers(&self) -> Vec<&Controller> {
        self.controllers
            .iter()
            .filter(|c| c.connected && c.identity_key.is_none())
            .collect()
    }

    /// Binding key used for a controller: its persistent key if reliable, otherwise a
    /// session-only live handle. Never derived from list order.
    pub(crate) fn binding_key(controller: &Controller) -> (String, bool) {
        match &controller.identity_key {
            Some(k) => (k.clone(), true),
            None => (format!("live:{}", controller.live_id), false),
        }
    }

    pub fn player_controller_status(&self, player_id: &str) -> PlayerControllerStatus {
        let player_bindings: Vec<&ControllerBinding> = self
            .bindings
            .iter()
            .filter(|b| b.player_id == player_id)
            .collect();
        if player_bindings.is_empty() {
            return PlayerControllerStatus::Unassigned;
        }

        // Conflict: a player holds multiple persistent controllers, or a key matches more than
        // one connected controller. Never silently choose one or swap identity.
        let persistent_bound: Vec<&ControllerBinding> = player_bindings
            .iter()
            .copied()
            .filter(|b| b.persistent)
            .collect();
        if persistent_bound.len() > 1 {
            return PlayerControllerStatus::Conflict {
                detail: "More than one controller is remembered for this player".into(),
            };
        }

        for binding in &player_bindings {
            if !binding.persistent {
                let live_id = binding.key.strip_prefix("live:").unwrap_or(&binding.key);
                let matches: Vec<&Controller> = self
                    .controllers
                    .iter()
                    .filter(|c| c.connected && c.live_id == live_id)
                    .collect();
                match matches.as_slice() {
                    [one] => {
                        if self.controller_owner_conflict(one, player_id) {
                            return PlayerControllerStatus::Conflict {
                                detail: "Controller is bound to more than one player".into(),
                            };
                        }
                        return PlayerControllerStatus::SessionOnly {
                            controller: (*one).clone(),
                        };
                    }
                    _ => continue,
                }
            }

            let matches: Vec<&Controller> = self
                .controllers
                .iter()
                .filter(|c| c.identity_key.as_deref() == Some(binding.key.as_str()))
                .collect();
            let connected_matches: Vec<&Controller> =
                matches.iter().copied().filter(|c| c.connected).collect();
            if connected_matches.len() > 1 {
                return PlayerControllerStatus::Conflict {
                    detail: "Two connected controllers share the same stored identity".into(),
                };
            }
            if let Some(controller) = connected_matches.first() {
                if self.controller_owner_conflict(controller, player_id) {
                    return PlayerControllerStatus::Conflict {
                        detail: "Controller is bound to more than one player".into(),
                    };
                }
                return PlayerControllerStatus::Remembered {
                    controller: (*controller).clone(),
                };
            }
            if let Some(known) = matches.first() {
                return PlayerControllerStatus::Disconnected {
                    name: known.name.clone(),
                    identity_kind: known.identity_kind.clone(),
                };
            }
        }

        // A persistent binding whose controller is not in the current fixture/device list is
        // still remembered as disconnected.
        if let Some(binding) = persistent_bound.first() {
            let name = if binding.label.trim().is_empty() {
                "Remembered controller".to_string()
            } else {
                binding.label.clone()
            };
            return PlayerControllerStatus::Disconnected {
                name,
                identity_kind: binding.key.split(':').next().unwrap_or("identity").into(),
            };
        }
        PlayerControllerStatus::Unassigned
    }

    fn controller_owner_conflict(&self, controller: &Controller, player_id: &str) -> bool {
        let (key, persistent) = Self::binding_key(controller);
        let owners: Vec<&str> = self
            .bindings
            .iter()
            .filter(|b| b.key == key && b.persistent == persistent)
            .map(|b| b.player_id.as_str())
            .collect();
        owners.iter().any(|o| *o != player_id) || owners.len() > 1
    }

    pub fn player_rows(&self) -> Vec<PlayerRow> {
        self.players
            .iter()
            .map(|p| PlayerRow {
                player: p.clone(),
                status: self.player_controller_status(&p.id),
            })
            .collect()
    }

    /// Connected players whose controllers resolve one-to-one, in player-list order.
    pub fn active_slots(&self) -> Vec<ActiveSlot> {
        let mut used_live_ids: Vec<String> = Vec::new();
        let mut out = Vec::new();
        for player in &self.players {
            let controller = match self.player_controller_status(&player.id) {
                PlayerControllerStatus::Remembered { controller } => (controller, true),
                PlayerControllerStatus::SessionOnly { controller } => (controller, false),
                _ => continue,
            };
            let (controller, persistent) = controller;
            if used_live_ids.contains(&controller.live_id) {
                continue;
            }
            used_live_ids.push(controller.live_id.clone());
            out.push(ActiveSlot {
                player_id: player.id.clone(),
                display_name: player.display_name.clone(),
                alias: player.alias.clone(),
                controller_live_id: controller.live_id.clone(),
                controller_name: controller.name.clone(),
                persistent,
            });
        }
        out
    }

    pub fn active_slot_count(&self) -> usize {
        self.active_slots().len()
    }

    pub fn validate(&self) -> Validation {
        let mut blockers = Vec::new();
        let mut warnings = Vec::new();

        if self.packs.is_empty() {
            blockers.push("No base Minecraft instance found. Prepare Prism, then Refresh.".into());
        } else if self.selected_pack().is_none() {
            blockers.push("Select a Minecraft instance.".into());
        }
        if let Some(pack) = self.selected_pack() {
            if !pack.started {
                blockers.push(format!(
                    "{} has never been started. Launch it once in Prism Launcher to finish setup, then try again.",
                    pack.name
                ));
            }
            if pack.controlify == Some(false) {
                warnings.push(format!(
                    "{}: Controlify was not detected. In-game controller support may be missing; launch is still allowed.",
                    pack.name
                ));
            } else if pack.controlify.is_none() {
                warnings.push(format!(
                    "{}: Controlify status is unknown until mod metadata is scanned. In-game controller support may be missing; launch is still allowed.",
                    pack.name
                ));
            }
            if self.selected_pack_is_duplicate_name() {
                warnings.push(format!(
                    "Pack name matches another instance; using stable ID {}.",
                    pack.id
                ));
            }
        }

        let slots = self.active_slots();
        if slots.is_empty() {
            blockers.push("Assign at least one connected controller to play.".into());
        }

        for row in self.player_rows() {
            if let PlayerControllerStatus::Conflict { detail } = row.status {
                blockers.push(format!("{}: {detail}.", row.player.display_name));
            }
        }

        // Unique aliases and valid Minecraft offline aliases.
        for player in &self.players {
            if let Err(reason) = validate_alias(&player.alias) {
                blockers.push(format!("{}: {reason}", player.display_name));
            }
        }
        for (i, a) in self.players.iter().enumerate() {
            for b in &self.players[i + 1..] {
                if a.alias.eq_ignore_ascii_case(&b.alias) {
                    blockers.push(format!(
                        "Alias {} is used by both {} and {}.",
                        a.alias, a.display_name, b.display_name
                    ));
                }
            }
        }

        if let Err(reason) = validate_server(&self.server) {
            blockers.push(reason);
        }

        if slots.len() > 4 {
            blockers.push("At most 4 local players are supported.".into());
        }
        if let Err(reason) = self.layout.support(slots.len().max(1)) {
            blockers.push(format!("Layout: {reason}."));
        }

        if slots.iter().any(|s| !s.persistent) {
            warnings.push(
                "A controller without a reliable serial is assigned for this session only; it will ask again after reconnect."
                    .into(),
            );
        }
        for slot in &slots {
            let port_fallback = self
                .controllers
                .iter()
                .find(|c| c.live_id == slot.controller_live_id)
                .is_some_and(|c| c.identity_kind.to_ascii_lowercase().contains("port"));
            if port_fallback {
                warnings.push(format!(
                    "{}'s controller is remembered by a lower-confidence USB port + model fallback; moving it to another port may require reassignment.",
                    slot.display_name
                ));
            }
        }
        let ambiguous = self.ambiguous_controllers().len();
        if ambiguous > 0 {
            warnings.push(format!(
                "{ambiguous} controller(s) cannot be told apart by identity; press a button to assign deliberately."
            ));
        }
        let disconnected = self
            .player_rows()
            .iter()
            .filter(|r| matches!(r.status, PlayerControllerStatus::Disconnected { .. }))
            .count();
        if disconnected > 0 {
            warnings.push(format!(
                "{disconnected} player(s) have a disconnected controller and are not included."
            ));
        }

        Validation { blockers, warnings }
    }

    fn selected_pack_is_duplicate_name(&self) -> bool {
        let Some(pack) = self.selected_pack() else {
            return false;
        };
        self.packs.iter().filter(|p| p.name == pack.name).count() > 1
    }

    /// Fixture-only Play. Validates, then either starts a simulated session or records a
    /// simulated failure. Never touches processes, files or devices.
    pub fn play_fixture(&mut self) -> Validation {
        if matches!(self.session, SessionState::SimulatedRunning { .. }) {
            let v = self.validate();
            self.last_validation = Some(v.clone());
            return v;
        }
        let validation = self.validate();
        self.last_validation = Some(validation.clone());
        if validation.is_ready() {
            let slots = self.active_slots();
            let layout = self.layout.resolve(slots.len());
            let rects = compute_layout(1280, 800, slots.len(), layout);
            let geometry = rects
                .iter()
                .enumerate()
                .map(|(i, r)| format!("slot {}: {}x{}", i + 1, r.w, r.h))
                .collect::<Vec<_>>()
                .join(", ");
            if self.simulate_failure {
                self.session = SessionState::SimulatedFailed {
                    message: format!(
                        "Fixture failure: display startup for {} was refused (simulated, no process launched).",
                        slots
                            .get(1)
                            .map(|s| s.display_name.as_str())
                            .unwrap_or("slot 2")
                    ),
                };
            } else {
                self.session = SessionState::SimulatedRunning {
                    slots: slots.len(),
                    layout,
                    summary: format!("{} simulated slot(s), {geometry}", slots.len()),
                };
            }
        }
        validation
    }

    pub fn stop_session(&mut self) {
        self.session = SessionState::Idle;
    }

    pub fn layout_preview(&self, screen_w: u32, screen_h: u32) -> Vec<SlotRect> {
        let slots = self.active_slot_count().max(1);
        compute_layout(screen_w, screen_h, slots, self.layout.resolve(slots))
    }
}
