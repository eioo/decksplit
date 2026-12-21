//! Catalog background scan, generation-token application and preference persistence.

use decksplit_core::geometry::LayoutChoice;
use decksplit_prism::{
    CatalogAvailability, CatalogScan, NativePreferences, catalog_watch_signature, load_preferences,
    save_preferences, scan_catalog,
};
use rune::{ImageCache, TextEdit, Tx, WakeKey, Waker};

use crate::catalog::{CatalogMessage, CatalogMode, CatalogStatus};
use crate::model::State;

const WATCH_INTERVAL_SECS: f64 = 0.75;
const CATALOG_WATCH_WAKE: WakeKey = WakeKey::new(0x6361_7461_6c6f_6701);

pub fn setup_catalog(s: &mut State, waker: Waker) {
    if s.catalog.mode == CatalogMode::Live {
        s.catalog.latest.set_waker(waker.clone());
        s.catalog.image_cache = Some(ImageCache::new(waker.clone()));
        crate::catalog_install::setup_prism_install(s, waker);
    }
}

pub fn poll_catalog(s: &mut State, tx: &mut Tx) -> bool {
    let mut changed = false;
    if s.catalog.mode == CatalogMode::Live {
        if !s.catalog.scan_started {
            s.request_catalog_scan();
            changed = true;
        }
        let now = tx.clock();
        if s.catalog.next_watch_poll <= 0.0 {
            s.catalog.next_watch_poll = now + WATCH_INTERVAL_SECS;
        }
        if now >= s.catalog.next_watch_poll {
            s.catalog.next_watch_poll = now + WATCH_INTERVAL_SECS;
            if !s.catalog.refreshing
                && !s.catalog.install.is_installing()
                && let Some(known) = s.catalog.watch_signature
                && catalog_watch_signature(&s.catalog.root) != known
            {
                s.request_catalog_scan();
                changed = true;
            }
        }
        tx.wake_at_key(CATALOG_WATCH_WAKE, s.catalog.next_watch_poll);
    }
    if let Some(message) = s.catalog.latest.take()
        && apply_catalog_message(s, message)
    {
        tx.instant();
        changed = true;
    }
    changed
}

fn apply_catalog_message(s: &mut State, message: CatalogMessage) -> bool {
    if message.generation != s.catalog.generation || message.root != s.catalog.root {
        // Stale generation/root token: never let an older scan replace newer state.
        return false;
    }
    s.catalog.applied_generation = message.generation;
    s.catalog.refreshing = false;
    s.catalog.watch_signature = Some(message.watch);

    match &message.prefs {
        Ok(Some(prefs)) => {
            s.catalog.prefs = prefs.clone();
            s.catalog.prefs_loaded = true;
            s.catalog.prefs_file_present = Some(true);
            s.catalog.prefs_error = None;
            s.log("Loaded native preferences (separate from legacy v4 state)");
        }
        Ok(None) => {
            s.catalog.prefs = NativePreferences::default();
            s.catalog.prefs_loaded = true;
            s.catalog.prefs_file_present = Some(false);
            s.catalog.prefs_error = None;
            s.log("No native preferences file yet — using defaults");
        }
        Err(error) => {
            s.catalog.prefs = NativePreferences::default();
            s.catalog.prefs_loaded = false;
            s.catalog.prefs_file_present = None;
            let message = error.to_string();
            s.log(format!("Native preferences not loaded: {message}"));
            s.catalog.prefs_error = Some(message);
        }
    }

    if s.catalog.mode == crate::catalog::CatalogMode::Live {
        match &message.prefs {
            Ok(Some(prefs)) => s.apply_live_preferences_identity(prefs),
            Ok(None) => s.apply_live_preferences_identity(&NativePreferences::default()),
            Err(_) => s.controllers.prefs_applied = true,
        }
    }

    match message.scan {
        Ok(scan) => {
            s.apply_catalog_scan(scan);
        }
        Err(error) => {
            let reason = error.to_string();
            s.log(format!("Prism catalog scan failed: {reason}"));
            if s.lobby.packs.is_empty() {
                s.catalog.status = CatalogStatus::Error(reason);
                s.catalog.stale_note = None;
            } else {
                s.catalog.stale_note = Some(format!(
                    "Rescan failed: {reason}. Keeping the last catalog results."
                ));
            }
        }
    }
    true
}

impl State {
    pub(crate) fn request_catalog_scan(&mut self) {
        if self.catalog.mode != CatalogMode::Live {
            return;
        }
        self.catalog.generation = self.catalog.generation.wrapping_add(1).max(1);
        let generation = self.catalog.generation;
        self.catalog.scan_started = true;
        self.catalog.refreshing = true;
        if self.lobby.packs.is_empty() && !self.catalog.install.is_installing() {
            self.catalog.status = CatalogStatus::Loading;
        }
        let root = self.catalog.root.clone();
        self.catalog.latest.request(generation, move |generation| {
            let watch = catalog_watch_signature(&root);
            let scan = scan_catalog(&root);
            let prefs = load_preferences(&root);
            CatalogMessage {
                generation,
                root,
                scan,
                prefs,
                watch,
            }
        });
    }

    fn apply_catalog_scan(&mut self, scan: CatalogScan) {
        let previous_selected = self.lobby.selected_pack.clone();
        let install_needed = scan.prism_exe.is_none();
        self.catalog.issues = scan.issues;
        self.catalog.generated_skipped = scan.generated_skipped;
        self.catalog.invalid_skipped = scan.invalid_skipped;
        self.catalog.prism_exe = scan.prism_exe;

        let availability = scan.availability;
        if availability != CatalogAvailability::Ready {
            self.lobby.packs.clear();
            self.lobby.selected_pack = None;
            self.lobby.last_validation = None;
            self.catalog.images.clear();
            self.catalog.stale_note = None;
            let (status, message) = match availability {
                CatalogAvailability::MissingRoot => (
                    CatalogStatus::MissingRoot,
                    format!("Prism root folder not found at {}", scan.root.display()),
                ),
                CatalogAvailability::MissingPrism => (
                    CatalogStatus::MissingPrism,
                    format!(
                        "PrismLauncher folder not found at {}",
                        scan.prism_dir.display()
                    ),
                ),
                CatalogAvailability::MissingInstances => (
                    CatalogStatus::MissingInstances,
                    format!(
                        "Prism instances folder not found at {}",
                        scan.instances_dir.display()
                    ),
                ),
                CatalogAvailability::Ready => unreachable!("handled above"),
            };
            self.catalog.status = status;
            self.log(message);
            if self.catalog.install.is_installing() {
                self.catalog.status = CatalogStatus::Installing;
            } else {
                self.maybe_auto_install_prism(install_needed);
            }
            return;
        }

        let mut loaded_images = Vec::new();
        if let Some(cache) = self.catalog.image_cache.as_ref() {
            for pack in &scan.packs {
                if let Some(icon) = &pack.icon {
                    loaded_images.push((pack.id.clone(), cache.load(icon.bytes.clone())));
                }
            }
        }
        self.catalog.images.clear();
        for (id, image) in loaded_images {
            self.catalog.images.insert(id, image);
        }

        self.lobby.packs = scan.packs.iter().map(|pack| pack.to_base_pack()).collect();
        self.lobby.last_validation = None;
        self.catalog.status = CatalogStatus::Ready;

        let mut stale_saved = None;
        let mut selected =
            previous_selected.filter(|id| self.lobby.packs.iter().any(|pack| &pack.id == id));
        if selected.is_none()
            && let Some(saved) = self.catalog.prefs.last_base_id.clone()
        {
            if self.lobby.packs.iter().any(|pack| pack.id == saved) {
                selected = Some(saved);
            } else {
                stale_saved = Some(saved);
            }
        }
        if selected.is_none() {
            selected = self.lobby.packs.first().map(|pack| pack.id.clone());
        }

        if selected != self.lobby.selected_pack {
            self.lobby.selected_pack = selected.clone();
            if let Some(id) = selected.clone() {
                self.apply_pack_preference(&id);
                self.sync_preferences_from_lobby();
                if self.catalog.prefs_loaded && self.catalog.prefs_error.is_none() {
                    self.persist_preferences();
                }
                if let Some(name) = self
                    .lobby
                    .packs
                    .iter()
                    .find(|pack| pack.id == id)
                    .map(|pack| pack.name.clone())
                {
                    self.log(format!("Selected pack {name} by stable ID {id}"));
                }
            }
        } else if self.lobby.selected_pack.is_none() {
            self.lobby.selected_pack = None;
        }

        if let Some(saved) = stale_saved {
            let chosen = self
                .lobby
                .selected_pack
                .clone()
                .unwrap_or_else(|| "none".into());
            let note = format!(
                "Saved last pack ID {saved:?} was not found in the catalog; selected {chosen}."
            );
            self.log(note.clone());
            self.catalog.stale_note = Some(note);
        } else if self.catalog.stale_note.is_some() {
            self.catalog.stale_note = None;
        }

        let summary = format!(
            "Prism catalog refreshed: {} base pack(s), {} generated ID(s) hidden, {} invalid skipped, {} issue(s)",
            self.lobby.packs.len(),
            self.catalog.generated_skipped,
            self.catalog.invalid_skipped,
            self.catalog.issues.len()
        );
        self.log(summary);
        if self.catalog.install.is_installing() {
            self.catalog.status = CatalogStatus::Installing;
        } else {
            self.maybe_auto_install_prism(install_needed);
        }
        if self.catalog.mode == crate::catalog::CatalogMode::Live && !self.catalog.fullscreen_synced
        {
            self.catalog.fullscreen_synced = true;
            crate::bridge_sync::spawn_fullscreen_sync(
                self.catalog.root.clone(),
                self.session_launch.bridge_script.as_ref(),
            );
        }
    }

    pub(crate) fn apply_pack_preference(&mut self, pack_id: &str) {
        let pref = self
            .catalog
            .prefs
            .pack_preferences
            .get(pack_id)
            .cloned()
            .unwrap_or_default();
        let slots = self.lobby.active_slot_count().max(1);
        let layout = if pref.layout.support(slots).is_ok() {
            pref.layout
        } else {
            self.log(format!(
                "Saved layout {} is not available for {slots} active player(s); using Automatic",
                pref.layout.label()
            ));
            LayoutChoice::Automatic
        };
        self.lobby.layout = layout;
        let server = pref.server.unwrap_or_default();
        self.lobby.server = server.clone();
        self.server_input = TextEdit::new(&server);
        self.layout_error = None;
        self.lobby.last_validation = None;
    }

    pub(crate) fn sync_preferences_from_lobby(&mut self) {
        if let Some(id) = self.lobby.selected_pack.clone() {
            self.catalog.prefs.last_base_id = Some(id.clone());
            let server = self.lobby.server.trim();
            let server = if server.is_empty() {
                None
            } else {
                Some(server.to_string())
            };
            let entry = self.catalog.prefs.pack_preferences.entry(id).or_default();
            entry.layout = self.lobby.layout;
            entry.server = server;
        }
        self.sync_identity_preferences();
    }

    pub(crate) fn persist_preferences(&mut self) {
        if !self.catalog.io_enabled() {
            return;
        }
        self.sync_preferences_from_lobby();
        match save_preferences(&self.catalog.root, &self.catalog.prefs) {
            Ok(()) => {
                self.catalog.prefs_loaded = true;
                self.catalog.prefs_file_present = Some(true);
                self.catalog.prefs_error = None;
                let id = self.lobby.selected_pack.as_deref().unwrap_or("none");
                self.log(format!(
                    "Saved native preferences (last pack {id}, layout {})",
                    self.lobby.layout.label()
                ));
            }
            Err(error) => {
                let message = error.to_string();
                if self.catalog.prefs_error.as_deref() != Some(message.as_str()) {
                    self.log(format!("Native preferences not saved: {message}"));
                }
                self.catalog.prefs_error = Some(message);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::apply_catalog_message;
    use crate::catalog::{CatalogMessage, CatalogStatus, CatalogUi};
    use crate::model::State;
    use decksplit_prism::{
        CatalogAvailability, CatalogPack, CatalogScan, NativePreferences, default_instances_dir,
        default_prism_dir,
    };
    use std::path::{Path, PathBuf};

    fn scan(root: &Path) -> CatalogScan {
        CatalogScan {
            availability: CatalogAvailability::Ready,
            root: root.to_path_buf(),
            prism_dir: default_prism_dir(root),
            instances_dir: default_instances_dir(root),
            prism_exe: None,
            packs: vec![
                CatalogPack {
                    id: "alpha-main".into(),
                    name: "Alpha".into(),
                    minecraft: "Minecraft 1.21.1".into(),
                    loader: "Fabric".into(),
                    controlify: None,
                    started: true,
                    icon: None,
                },
                CatalogPack {
                    id: "beta-main".into(),
                    name: "Beta".into(),
                    minecraft: "Minecraft 1.20.1".into(),
                    loader: "Forge".into(),
                    controlify: None,
                    started: true,
                    icon: None,
                },
            ],
            issues: Vec::new(),
            generated_skipped: 1,
            invalid_skipped: 0,
        }
    }

    #[test]
    fn stale_generation_is_ignored_and_missing_last_pack_falls_back() {
        let root = PathBuf::from("/home/deck/DeckSplit/data");
        let mut state = State {
            catalog: CatalogUi::synthetic(root.clone(), "--root"),
            ..State::default()
        };
        state.lobby.packs.clear();
        state.lobby.selected_pack = None;
        state.catalog.generation = 2;
        state.catalog.applied_generation = 1;
        state.catalog.watch_signature = Some(9);
        state.catalog.prefs = NativePreferences {
            last_base_id: Some("gone-pack".into()),
            ..NativePreferences::default()
        };
        state.catalog.prefs_loaded = true;

        let stale = CatalogMessage {
            generation: 1,
            root: root.clone(),
            scan: Ok(scan(&root)),
            prefs: Ok(Some(NativePreferences::default())),
            watch: 5,
        };
        assert!(!apply_catalog_message(&mut state, stale));
        assert!(state.lobby.packs.is_empty());
        assert_eq!(state.catalog.status, CatalogStatus::Loading);
        assert_eq!(state.catalog.watch_signature, Some(9));

        let current = CatalogMessage {
            generation: 2,
            root: root.clone(),
            scan: Ok(scan(&root)),
            prefs: Ok(Some(state.catalog.prefs.clone())),
            watch: 7,
        };
        assert!(apply_catalog_message(&mut state, current));
        assert_eq!(state.catalog.applied_generation, 2);
        assert_eq!(state.catalog.watch_signature, Some(7));
        assert_eq!(state.catalog.status, CatalogStatus::Ready);
        assert_eq!(state.lobby.selected_pack.as_deref(), Some("alpha-main"));
        assert!(
            state
                .catalog
                .stale_note
                .as_deref()
                .unwrap_or("")
                .contains("gone-pack")
        );
        assert!(state.catalog.prefs_error.is_none());
    }
}
