//! App-owned UI state, overlay state and draft editing.
//!
//! All real decisions (validation, bindings, geometry) live in `decksplit-core`; this layer only
//! holds Rune text-edit state, transient overlay/focus state and the fixture event log.

use std::path::PathBuf;

use decksplit_core::{LobbyState, PaletteAssignment, fixtures};
use rune::{TextEdit, Tx};

use crate::catalog::CatalogUi;
use crate::controller_runtime::{ControllerSource, ControllersUi};
use crate::pack_export::PackExportUi;
use crate::session_runtime::{LiveSessionUi, SessionLaunchConfig};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DetailsView {
    Main,
    Assign,
    Swap,
    SwapConfirm { target_id: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Overlay {
    Menu,
    Settings,
    Logs,
    About,
    OpenPrism,
    Issues,
    PackPicker,
    Connection,
    Join,
    PlayerDetails {
        player_id: String,
        view: DetailsView,
    },
}

pub struct State {
    pub lobby: LobbyState,
    pub catalog: CatalogUi,
    pub controllers: ControllersUi,
    pub server_input: TextEdit,
    pub overlay: Option<Overlay>,
    pub opener: String,
    pub modal_error: Option<String>,
    pub layout_error: Option<String>,
    pub palette: PaletteAssignment,
    pub events: Vec<String>,
    pub focused_preview_player: Option<String>,
    pub initial_focus_pending: bool,
    pub window_focused: bool,
    pub session_launch: SessionLaunchConfig,
    pub live_session: LiveSessionUi,
    pub pack_export: PackExportUi,
}

impl Default for State {
    fn default() -> Self {
        let lobby = fixtures::lobby();
        let server_input = TextEdit::new(&lobby.server);
        let palette = PaletteAssignment::from_players(lobby.players.iter().map(|p| p.id.as_str()));
        Self {
            lobby,
            catalog: CatalogUi::fixture(),
            controllers: ControllersUi::default(),
            server_input,
            overlay: None,
            opener: "settings".into(),
            modal_error: None,
            layout_error: None,
            palette,
            events: vec![
                "Fixture lobby initialized — deterministic data; no Prism, game or controller access."
                    .into(),
            ],
            focused_preview_player: None,
            initial_focus_pending: true,
            window_focused: true,
            session_launch: SessionLaunchConfig::default(),
            live_session: LiveSessionUi::default(),
            pack_export: PackExportUi::default(),
        }
    }
}

impl State {
    /// Initial state for a real launch: read-only Prism catalog, live controller discovery,
    /// persisted native preferences and M5 isolated-slot session launch. Player/controller
    /// assignment starts from prefs or empty bindings, never from fixture controller keys.
    pub fn live(
        root: PathBuf,
        root_source: impl Into<String>,
        controller_source: ControllerSource,
        session_launch: SessionLaunchConfig,
        prism_install_enabled: bool,
    ) -> Self {
        let mut state = Self {
            session_launch,
            ..Self::default()
        };
        let root_source = root_source.into();
        let controller_label = controller_source.label();
        state.catalog = CatalogUi::live(root.clone(), root_source.clone());
        state.catalog.install.enabled = prism_install_enabled;
        state.controllers = ControllersUi::with_source(controller_source);
        state.lobby.packs.clear();
        state.lobby.selected_pack = None;
        state.lobby.layout = decksplit_core::LayoutChoice::Automatic;
        state.lobby.server.clear();
        state.lobby.controllers.clear();
        state.lobby.bindings.clear();
        state.lobby.assignment = None;
        state.server_input = TextEdit::new("");
        state.lobby.last_validation = None;
        state.events = vec![format!(
            "Live mode — managed Prism root {} (source: {}); controllers: {}; Play prepares isolated slots via the maintained bridge.",
            root.display(),
            root_source,
            controller_label
        )];
        state
    }

    pub fn log(&mut self, message: impl Into<String>) {
        self.events.push(message.into());
        if self.events.len() > 80 {
            self.events.remove(0);
        }
    }

    pub fn reset_palette(&mut self) {
        self.palette =
            PaletteAssignment::from_players(self.lobby.players.iter().map(|p| p.id.as_str()));
    }

    pub fn player_color(&self, player_id: &str) -> crate::theme::PlayerColor {
        crate::theme::player_color(self.palette.slot_for(player_id).unwrap_or(0))
    }

    pub fn open_overlay(&mut self, overlay: Overlay) {
        let opener = match &overlay {
            Overlay::Menu | Overlay::Settings | Overlay::Logs | Overlay::About => "settings",
            Overlay::PackPicker => "pack.change",
            Overlay::Connection => "connection.open",
            Overlay::Issues => "preflight.details",
            Overlay::OpenPrism => "pack.open_prism",
            Overlay::Join => "player.join",
            Overlay::PlayerDetails { player_id, .. } => {
                // Replaced below with the card opener unless already opened explicitly.
                let _ = player_id;
                "player.card:unknown"
            }
        };
        let opener = match &overlay {
            Overlay::PlayerDetails { player_id, .. } => format!("player.card:{player_id}"),
            _ => opener.to_owned(),
        };
        self.open_overlay_from(overlay, opener);
    }

    pub fn open_overlay_from(&mut self, overlay: Overlay, opener: impl Into<String>) {
        if !matches!(overlay, Overlay::PlayerDetails { .. }) {
            self.lobby.cancel_assignment();
        }
        if matches!(overlay, Overlay::Connection) {
            self.server_input = TextEdit::new(&self.lobby.server);
        }
        self.modal_error = None;
        self.opener = opener.into();
        self.overlay = Some(overlay);
    }

    pub fn open_player_details(&mut self, player_id: &str, opener: impl Into<String>) {
        self.lobby.cancel_assignment();
        self.modal_error = None;
        self.opener = opener.into();
        self.overlay = Some(Overlay::PlayerDetails {
            player_id: player_id.to_owned(),
            view: DetailsView::Main,
        });
    }

    /// Escape, scrim click and Close share this single state machine: subviews step back first.
    pub fn close_overlay(&mut self, tx: &mut Tx) {
        match self.overlay.clone() {
            Some(Overlay::PlayerDetails {
                player_id,
                view: DetailsView::SwapConfirm { target_id },
            }) => {
                self.modal_error = None;
                self.overlay = Some(Overlay::PlayerDetails {
                    player_id: player_id.clone(),
                    view: DetailsView::Swap,
                });
                // Return to the swap list and focus the same target when it still exists, else
                // the first other active player, else the Back action.
                let target_focus = self
                    .lobby
                    .active_slots()
                    .into_iter()
                    .find(|slot| slot.player_id == target_id && slot.player_id != player_id)
                    .or_else(|| {
                        self.lobby
                            .active_slots()
                            .into_iter()
                            .find(|slot| slot.player_id != player_id)
                    })
                    .map(|slot| format!("dialog.player_details.swap_target:{}", slot.player_id))
                    .unwrap_or_else(|| "dialog.player_details.swap_cancel".to_string());
                tx.focus_when_shown(target_focus, true);
                tx.instant();
            }
            Some(Overlay::PlayerDetails { player_id, view }) if view != DetailsView::Main => {
                let was_assign = view == DetailsView::Assign;
                self.lobby.cancel_assignment();
                self.modal_error = None;
                self.overlay = Some(Overlay::PlayerDetails {
                    player_id,
                    view: DetailsView::Main,
                });
                if was_assign {
                    self.log("Controller assignment cancelled");
                    tx.focus("dialog.player_details.assign", true);
                } else {
                    tx.focus("dialog.player_details.swap", true);
                }
                tx.instant();
            }
            _ => {
                if matches!(self.overlay, Some(Overlay::PlayerDetails { .. })) {
                    self.lobby.cancel_assignment();
                }
                self.overlay = None;
                self.modal_error = None;
                tx.instant();
            }
        }
    }

    pub fn modal_opener(&self) -> String {
        self.opener.clone()
    }
}

pub fn poll(s: &mut State, seconds: f64, tx: &mut Tx) -> bool {
    let focus = initial_focus_poll(s, seconds, tx);
    let catalog = crate::catalog::poll_catalog(s, tx);
    let controllers = crate::controller_runtime::poll_controllers(s, seconds, tx);
    let session = crate::session_runtime::poll_session(s, seconds, tx);
    let install = crate::catalog_install::poll_prism_install(s, tx);
    let export = crate::pack_export::poll_pack_export(s, tx);
    focus || catalog || controllers || session || install || export
}

/// Native window focus callback: controller input/navigation is only live while the window is
/// active. Blur resets held navigation state and drops queued input without emitting actions.
pub fn on_window_focus(s: &mut State, focused: bool, tx: &mut Tx) {
    if s.window_focused == focused {
        return;
    }
    s.window_focused = focused;
    s.controllers.nav.reset();
    s.controllers.suppressed_buttons.clear();
    if !focused {
        if let Ok(mut inbox) = s.controllers.inbox.lock() {
            inbox.inputs.clear();
        }
        if s.controllers.live() {
            s.log("Window lost focus — controller input paused");
        }
    } else if s.controllers.live() {
        s.log("Window focused — controller input enabled");
    }
    tx.instant();
}

/// One-time deterministic initial-focus rule for the main lobby/session.
///
/// Empty pack selection -> `pack.change`; no players -> `player.join`; otherwise first player's
/// card. Modals focus their own autofocus control. Never activates the focused action.
pub fn initial_focus_poll(s: &mut State, _seconds: f64, tx: &mut Tx) -> bool {
    if !s.initial_focus_pending {
        return false;
    }
    if s.overlay.is_some() {
        s.initial_focus_pending = false;
        return false;
    }
    s.initial_focus_pending = false;
    if let Some(phase) = &s.live_session.phase {
        let key = match phase.stage {
            crate::session_runtime::LiveSessionStage::Failed { .. } => "session-return-lobby",
            _ => "stop-session",
        };
        tx.focus_when_shown(key, true);
        return true;
    }
    let key = match &s.lobby.session {
        decksplit_core::SessionState::SimulatedRunning { .. } => "stop-session".to_string(),
        decksplit_core::SessionState::SimulatedFailed { .. } => "retry-session".to_string(),
        decksplit_core::SessionState::Idle => {
            if s.lobby.selected_pack.is_none() {
                "pack.change".to_string()
            } else if let Some(first) = s.lobby.players.first() {
                format!("player.card:{}", first.id)
            } else {
                "player.join".to_string()
            }
        }
    };
    tx.focus_when_shown(key, true);
    true
}
