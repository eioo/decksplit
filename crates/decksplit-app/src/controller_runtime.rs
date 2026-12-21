//! Live controller discovery reconciliation, preferences and app-level navigation.
//!
//! The discovery/input worker lives in `controller_worker`; this module converts snapshots to
//! pure core state, applies remembered bindings and maps controller actions to Rune focus/modal
//! APIs without global input injection.

use std::collections::BTreeMap;
use std::time::Duration;

use decksplit_core::{
    Controller, ControllerBinding, NavAction, PadAxis, PadButton, PadInput, SessionState,
    split_binding_key,
};
use decksplit_platform::input::PadSignal;
use decksplit_platform::{ControllerSnapshot, PlatformController};
use decksplit_prism::{NativeControllerBinding, NativePlayer, NativePreferences};
use rune::{Key, KeyEvent, LiveRegion, Tx};

use crate::catalog::CatalogMode;
use crate::model::{DetailsView, Overlay, State};

pub use crate::controller_worker::{ControllerSource, ControllersUi, setup_controller_runtime};

fn platform_controller_to_core(controller: &PlatformController) -> Controller {
    let identity_kind = match &controller.identity {
        Some(evidence) => evidence.label.clone(),
        None if controller.virtual_device => "Virtual controller — no reliable identity".into(),
        None => "No reliable identity — ambiguous".into(),
    };
    Controller {
        live_id: controller.live_id.clone(),
        name: controller.name.clone(),
        identity_kind,
        identity_key: controller.identity.as_ref().map(|evidence| evidence.key()),
        connected: true,
    }
}

fn core_input(signal: &PadSignal) -> Option<PadInput> {
    match signal {
        PadSignal::Button { button, pressed } => Some(PadInput::Button {
            button: match button {
                decksplit_platform::input::PadButton::South => PadButton::South,
                decksplit_platform::input::PadButton::East => PadButton::East,
                decksplit_platform::input::PadButton::North => PadButton::North,
                decksplit_platform::input::PadButton::West => PadButton::West,
                decksplit_platform::input::PadButton::Start => PadButton::Start,
                decksplit_platform::input::PadButton::Select => PadButton::Select,
                decksplit_platform::input::PadButton::DpadUp => PadButton::DpadUp,
                decksplit_platform::input::PadButton::DpadDown => PadButton::DpadDown,
                decksplit_platform::input::PadButton::DpadLeft => PadButton::DpadLeft,
                decksplit_platform::input::PadButton::DpadRight => PadButton::DpadRight,
            },
            pressed: *pressed,
        }),
        PadSignal::Axis { axis, value } => Some(PadInput::Axis {
            axis: match axis {
                decksplit_platform::input::PadAxis::LeftX => PadAxis::LeftX,
                decksplit_platform::input::PadAxis::LeftY => PadAxis::LeftY,
            },
            value: *value,
        }),
    }
}

impl State {
    pub(crate) fn focus_scope(&self) -> &'static str {
        match &self.overlay {
            None => "root",
            Some(Overlay::Menu) => "settings-menu-dialog",
            Some(Overlay::Settings) => "settings-dialog",
            Some(Overlay::Logs) => "logs-dialog",
            Some(Overlay::About) => "about-dialog",
            Some(Overlay::OpenPrism) => "open-prism-dialog",
            Some(Overlay::Issues) => "issues-dialog",
            Some(Overlay::PackPicker) => "pack-dialog",
            Some(Overlay::Connection) => "connection-dialog",
            Some(Overlay::Join) => "join-dialog",
            Some(Overlay::PlayerDetails { .. }) => "player-details-dialog",
        }
    }

    pub(crate) fn live_capture_waiting(&self) -> bool {
        matches!(
            self.overlay,
            Some(Overlay::PlayerDetails {
                view: DetailsView::Assign,
                ..
            })
        ) && self
            .lobby
            .assignment
            .as_ref()
            .is_some_and(|flow| flow.captured.is_none())
    }

    pub(crate) fn capture_live_controller(&mut self, live_id: &str, tx: &mut Tx) -> bool {
        let controller_name = self
            .lobby
            .controllers
            .iter()
            .find(|controller| controller.live_id == live_id && controller.connected)
            .map(|controller| controller.name.clone());
        let player_name = self.lobby.assignment.as_ref().and_then(|flow| {
            self.lobby
                .players
                .iter()
                .find(|player| player.id == flow.player_id)
                .map(|player| player.display_name.clone())
        });
        let Some(controller_name) = controller_name else {
            return false;
        };
        if !self.lobby.capture_fixture_press(live_id) {
            return false;
        }
        self.modal_error = None;
        if let Some(player) = player_name {
            self.log(format!(
                "Live button press captured: {controller_name} for {player} (read-only evdev input)"
            ));
        }
        tx.focus("dialog.player_details.confirm", true);
        tx.announce(
            "Controller captured. Confirm to assign.",
            rune::LiveRegion::Polite,
        );
        true
    }

    pub(crate) fn apply_controller_snapshot(&mut self, snapshot: ControllerSnapshot) -> bool {
        let old = std::mem::take(&mut self.lobby.controllers);
        let old_issues = std::mem::take(&mut self.controllers.issues);
        let mut next = Vec::new();
        let mut ignored_names = Vec::new();
        for controller in &snapshot.controllers {
            if controller.virtual_device || controller.steam_input {
                ignored_names.push(controller.name.clone());
                continue;
            }
            next.push(platform_controller_to_core(controller));
        }
        let old_by_key: BTreeMap<String, Controller> = old
            .iter()
            .map(|controller| {
                (
                    controller
                        .identity_key
                        .clone()
                        .unwrap_or_else(|| format!("live:{}", controller.live_id)),
                    controller.clone(),
                )
            })
            .collect();
        let new_by_key: BTreeMap<String, Controller> = next
            .iter()
            .map(|controller| {
                (
                    controller
                        .identity_key
                        .clone()
                        .unwrap_or_else(|| format!("live:{}", controller.live_id)),
                    controller.clone(),
                )
            })
            .collect();

        for (key, controller) in &new_by_key {
            match old_by_key.get(key) {
                None => self.log(format!(
                    "Controller connected: {} ({})",
                    controller.name, controller.identity_kind
                )),
                Some(previous) if previous.live_id != controller.live_id => self.log(format!(
                    "Controller re-matched by opaque identity after node change: {}",
                    controller.name
                )),
                _ => {}
            }
        }
        for (key, controller) in &old_by_key {
            if !new_by_key.contains_key(key) {
                self.log(format!(
                    "Controller disconnected: {} ({})",
                    controller.name, controller.identity_kind
                ));
            }
        }
        for name in &ignored_names {
            if !self.controllers.ignored_names.contains(name) {
                self.log(format!(
                    "Ignored virtual/Steam Input controller: {name} (prevents a duplicate slot)"
                ));
            }
        }
        for issue in &snapshot.issues {
            if !old_issues.contains(issue) {
                self.log(format!("Controller discovery issue: {}", issue.message));
            }
        }
        self.controllers.ignored_names = ignored_names;
        self.controllers.ignored_virtual = self.controllers.ignored_names.len();
        self.controllers.connected = next.len();
        self.controllers.issues = snapshot.issues.clone();
        self.controllers.last_snapshot = snapshot;
        self.controllers.last_error = None;
        self.lobby.controllers = next;
        self.lobby.last_validation = None;

        if let Some(flow) = self.lobby.assignment.as_mut()
            && let Some(captured) = &flow.captured
            && !self
                .lobby
                .controllers
                .iter()
                .any(|controller| controller.live_id == captured.live_id)
        {
            flow.captured = None;
            self.modal_error = None;
            self.log("Captured controller disconnected before confirmation; press a button again");
        }
        true
    }

    pub(crate) fn apply_live_preferences_identity(&mut self, prefs: &NativePreferences) {
        if self.catalog.mode != CatalogMode::Live || self.controllers.prefs_applied {
            return;
        }
        self.controllers.prefs_applied = true;
        if !prefs.players.is_empty() {
            self.lobby.players = prefs
                .players
                .iter()
                .map(|player| decksplit_core::Player {
                    id: player.id.clone(),
                    display_name: player.display_name.clone(),
                    alias: player.offline_alias.clone(),
                })
                .collect();
            self.reset_palette();
        }
        self.lobby.bindings = prefs
            .controller_bindings
            .iter()
            .map(|binding| ControllerBinding {
                key: decksplit_core::binding_key(&binding.fingerprint_kind, &binding.fingerprint),
                player_id: binding.player_id.clone(),
                persistent: true,
                label: binding.label.clone(),
            })
            .collect();
        self.lobby.last_validation = None;
        self.log(format!(
            "Applied native identity preferences: {} player(s), {} remembered controller binding(s)",
            self.lobby.players.len(),
            self.lobby.bindings.len()
        ));
    }

    pub(crate) fn sync_identity_preferences(&mut self) {
        if self.catalog.mode != CatalogMode::Live || !self.controllers.prefs_applied {
            return;
        }
        self.catalog.prefs.players = self
            .lobby
            .players
            .iter()
            .map(|player| NativePlayer {
                id: player.id.clone(),
                display_name: player.display_name.clone(),
                offline_alias: player.alias.clone(),
            })
            .collect();
        self.catalog.prefs.controller_bindings = self
            .lobby
            .bindings
            .iter()
            .filter(|binding| binding.persistent)
            .map(|binding| {
                let (kind, fingerprint) = split_binding_key(&binding.key);
                let label = if binding.label.trim().is_empty() {
                    self.lobby
                        .controllers
                        .iter()
                        .find(|controller| {
                            controller.identity_key.as_deref() == Some(binding.key.as_str())
                        })
                        .map(|controller| controller.name.clone())
                        .unwrap_or_default()
                } else {
                    binding.label.clone()
                };
                NativeControllerBinding {
                    fingerprint_kind: kind.to_string(),
                    fingerprint: fingerprint.to_string(),
                    player_id: binding.player_id.clone(),
                    label,
                }
            })
            .collect();
    }

    pub(crate) fn request_controller_rescan(&mut self) {
        if self.controllers.live() {
            self.log(format!(
                "Controller rescan requested ({})",
                self.controllers.source.label()
            ));
        }
    }

    pub(crate) fn quick_connect_on_start(&mut self, live_id: &str, tx: &mut Tx) -> bool {
        if self.overlay.is_some()
            || self.live_session.is_active()
            || !matches!(self.lobby.session, SessionState::Idle)
        {
            return false;
        }
        let Some(assignment) = self.lobby.quick_assign_first_available(live_id) else {
            return false;
        };
        self.modal_error = None;
        let scope = if assignment.persistent {
            "remembered"
        } else {
            "this session only"
        };
        self.log(format!(
            "Start pressed: assigned {} to {} ({scope})",
            assignment.controller_name, assignment.display_name
        ));
        if self.catalog.mode == CatalogMode::Live {
            self.persist_preferences();
        }
        tx.announce(
            format!(
                "Assigned {} to {}",
                assignment.controller_name, assignment.display_name
            ),
            LiveRegion::Polite,
        );
        tx.instant();
        true
    }

    pub(crate) fn apply_nav_action(&mut self, action: NavAction, tx: &mut Tx) -> bool {
        match action {
            NavAction::FocusNext => {
                let scope = self.focus_scope();
                tx.focus_next_in(scope, true);
                true
            }
            NavAction::FocusPrevious => {
                let scope = self.focus_scope();
                tx.focus_previous_in(scope, true);
                true
            }
            NavAction::Confirm => {
                if self.live_capture_waiting() {
                    return false;
                }
                if tx.focused().is_some() {
                    tx.send_key(KeyEvent::from(Key::Enter));
                    true
                } else {
                    let scope = self.focus_scope();
                    tx.focus_next_in(scope, true);
                    true
                }
            }
            NavAction::Back => {
                if self.overlay.is_some() {
                    self.close_overlay(tx);
                    true
                } else if self.live_session.is_active()
                    || !matches!(self.lobby.session, SessionState::Idle)
                {
                    self.stop_session(tx);
                    true
                } else {
                    false
                }
            }
            NavAction::Refresh => match &self.overlay {
                None | Some(Overlay::PackPicker) => {
                    self.refresh_catalog_action(tx);
                    true
                }
                _ => false,
            },
        }
    }
}

/// Drain worker snapshots/input, reconcile snapshots and apply app-level controller navigation.
pub fn poll_controllers(s: &mut State, seconds: f64, tx: &mut Tx) -> bool {
    if !s.controllers.live() || !s.controllers.started {
        return false;
    }
    let (snapshot, inputs, notes) = {
        let Ok(mut inbox) = s.controllers.inbox.lock() else {
            return false;
        };
        (
            inbox.snapshot.take(),
            inbox.inputs.drain(..).collect::<Vec<_>>(),
            inbox.notes.drain(..).collect::<Vec<_>>(),
        )
    };
    let mut changed = false;
    if let Some((revision, result)) = snapshot
        && revision > s.controllers.applied_revision
    {
        s.controllers.applied_revision = revision;
        match result {
            Ok(snapshot) => changed |= s.apply_controller_snapshot(snapshot),
            Err(reason) => {
                if s.controllers.last_error.as_deref() != Some(reason.as_str()) {
                    s.controllers.last_error = Some(reason.clone());
                    s.log(format!("Controller snapshot unavailable: {reason}"));
                    changed = true;
                }
            }
        }
    }
    for note in notes {
        if !s.controllers.issues.contains(&note) {
            s.controllers.issues.push(note.clone());
            s.log(format!("Controller input note: {}", note.message));
            changed = true;
        }
    }
    if !s.window_focused {
        s.controllers.nav.reset();
        s.controllers.suppressed_buttons.clear();
        if changed {
            tx.instant();
        }
        return changed;
    }
    for event in inputs {
        let Some(input) = core_input(&event.signal) else {
            continue;
        };
        if let PadInput::Button { button, pressed } = input
            && !pressed
        {
            s.controllers.suppressed_buttons.remove(&button);
        }
        let update = s.controllers.nav.on_input(input, seconds);
        let capture_mode = s.live_capture_waiting();
        if capture_mode {
            if let Some(button) = update.new_press {
                s.controllers.suppressed_buttons.insert(button);
                if s.capture_live_controller(&event.live_id, tx) {
                    tx.instant();
                    changed = true;
                }
            }
            continue;
        }
        if s.controllers.suppressed_buttons.is_empty() {
            if update.new_press == Some(PadButton::Start) {
                changed |= s.quick_connect_on_start(&event.live_id, tx);
            }
            for action in update.actions {
                changed |= s.apply_nav_action(action, tx);
            }
        }
    }
    let repeat_allowed = s.window_focused
        && !s.live_capture_waiting()
        && s.controllers.suppressed_buttons.is_empty();
    if let Some(action) = s.controllers.nav.tick(seconds)
        && repeat_allowed
    {
        changed |= s.apply_nav_action(action, tx);
    }
    if let Some(next) = s.controllers.nav.next_repeat_at() {
        let wait = (next - seconds).max(0.01);
        tx.wake_after(Duration::from_secs_f64(wait));
    }
    if changed {
        tx.instant();
    }
    changed
}

#[cfg(test)]
#[path = "controller_runtime_tests.rs"]
mod tests;
