//! Catalog/preference-facing actions. Fixture mode keeps its M1.5 behavior; only Live mode
//! performs filesystem reads/writes or launches the portable Prism executable.

use decksplit_core::ServerDraft;
use decksplit_core::geometry::LayoutChoice;
use rune::{LiveRegion, Tx};

use crate::model::State;

impl State {
    pub(crate) fn ensure_initial_scan(&mut self, tx: &mut Tx) {
        if self.catalog.mode == crate::catalog::CatalogMode::Live && !self.catalog.scan_started {
            self.request_catalog_scan();
            tx.instant();
        }
    }

    pub(crate) fn refresh_catalog_action(&mut self, tx: &mut Tx) {
        match self.catalog.mode {
            crate::catalog::CatalogMode::Live => {
                self.request_catalog_scan();
                self.log(format!(
                    "Refreshing read-only Prism catalog from {}",
                    self.catalog.root.display()
                ));
                tx.announce("Refreshing Prism catalog", LiveRegion::Polite);
                tx.instant();
            }
            crate::catalog::CatalogMode::Synthetic => {
                self.log("Catalog refresh is simulated in this preview scene; no file is read");
                tx.instant();
            }
            crate::catalog::CatalogMode::Fixture => {
                self.log("Fixture catalog has no live Prism root to refresh");
                tx.instant();
            }
        }
    }

    pub(crate) fn open_prism_action(&mut self, tx: &mut Tx) {
        match self.catalog.mode {
            crate::catalog::CatalogMode::Fixture | crate::catalog::CatalogMode::Synthetic => {
                self.open_overlay(crate::model::Overlay::OpenPrism);
            }
            crate::catalog::CatalogMode::Live => {
                match decksplit_prism::launch_prism(&self.catalog.root) {
                    Ok(executable) => {
                        self.modal_error = None;
                        self.log(format!(
                            "Opened portable Prism Launcher via {executable} (no Minecraft launch)"
                        ));
                        tx.announce("Prism Launcher opened", LiveRegion::Polite);
                    }
                    Err(reason) => {
                        self.log(format!("Open Prism unavailable: {reason}"));
                        self.open_overlay(crate::model::Overlay::OpenPrism);
                        self.modal_error = Some(reason.clone());
                        tx.announce(reason, LiveRegion::Assertive);
                    }
                }
            }
        }
    }

    pub fn choose_pack(&mut self, pack_id: &str, tx: &mut Tx) {
        let name = self
            .lobby
            .packs
            .iter()
            .find(|p| p.id == pack_id)
            .map(|p| p.name.clone());
        let exists = self.lobby.packs.iter().any(|p| p.id == pack_id);
        if self.catalog.live_ui() && exists {
            // Remember the outgoing pack before switching so its layout/server are not lost.
            self.sync_preferences_from_lobby();
        }
        if self.lobby.select_pack(pack_id) {
            if self.catalog.live_ui() {
                self.apply_pack_preference(pack_id);
                self.sync_preferences_from_lobby();
                self.persist_preferences();
            }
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

    pub fn select_layout(&mut self, layout: LayoutChoice) {
        match self.lobby.select_layout(layout) {
            Ok(()) => {
                self.layout_error = None;
                self.log(format!("Layout set to {}", layout.label()));
                if self.catalog.live_ui() {
                    self.sync_preferences_from_lobby();
                    self.persist_preferences();
                }
            }
            Err(reason) => {
                self.layout_error = Some(reason.to_string());
                self.log(format!("Layout rejected: {reason}"));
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
                } else if self.catalog.live_ui() {
                    self.log(format!(
                        "Server set to {value} (per-pack native preference; no network contact)"
                    ));
                } else {
                    self.log(format!("Server set to {value} (fixture preference only)"));
                }
                if self.catalog.live_ui() {
                    self.sync_preferences_from_lobby();
                    self.persist_preferences();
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
}
