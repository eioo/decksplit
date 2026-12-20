//! Read-only Prism catalog and native preference persistence for DeckSplit M2.
//!
//! Nothing in this crate launches Minecraft, modifies Prism metadata or writes the legacy
//! `decksplit-v4.json`. Catalog discovery only reads `instance.cfg`, `mmc-pack.json`, icons and
//! the legacy state needed to hide generated player instances. Native preferences live in a
//! separate versioned `decksplit-native.json`.

mod catalog;
mod parse;
mod preferences;
mod root;

pub use catalog::{
    CatalogAvailability, CatalogIcon, CatalogIssue, CatalogPack, CatalogScan, CatalogScanError,
    scan_catalog,
};
pub use preferences::{
    NATIVE_PREFERENCES_FILE, NATIVE_SCHEMA_VERSION, NativeControllerBinding, NativePlayer,
    NativePreferences, PackPreference, PrefsError, load_preferences, save_preferences,
};
pub use root::{
    DEFAULT_ROOT_DIR, ROOT_ENV, RootConfig, default_instances_dir, default_prism_dir,
    detect_prism_executable, launch_prism, resolve_root, root_from_env, safe_component,
};
