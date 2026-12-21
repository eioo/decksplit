//! Read-only Prism catalog and native preference persistence for DeckSplit M2.
//!
//! Nothing in this crate launches Minecraft, modifies Prism metadata or writes the legacy
//! `decksplit-v4.json`. Catalog discovery only reads `instance.cfg`, `mmc-pack.json`, icons and
//! the legacy state needed to hide generated player instances. Native preferences live in a
//! separate versioned `decksplit-native.json`.

mod archive;
mod catalog;
mod controlify;
mod install;
mod parse;
mod preferences;
mod release;
mod root;
mod watch;

pub use catalog::{
    CatalogAvailability, CatalogIcon, CatalogIssue, CatalogPack, CatalogScan, CatalogScanError,
    scan_catalog,
};
pub use install::{
    InstallPhase, PrismInstallOutcome, install_latest_prism, install_prism_archive,
    install_prism_release, prism_install_needed,
};
pub use preferences::{
    NATIVE_PREFERENCES_FILE, NATIVE_SCHEMA_VERSION, NativeControllerBinding, NativePlayer,
    NativePreferences, PackPreference, PrefsError, load_preferences, save_preferences,
};
pub use release::{
    DOWNLOAD_ORIGIN, InstallError, PrismRelease, RELEASES_URL, matches_prism_asset,
    select_latest_release, valid_stable_tag,
};
pub use root::{
    DEFAULT_ROOT_DIR, LEGACY_ROOT_DIR, ROOT_ENV, RootConfig, default_instances_dir,
    default_prism_dir, detect_prism_executable, launch_prism, legacy_default_root,
    migrate_legacy_default_root, resolve_root, root_from_env, safe_component,
};
pub use watch::catalog_watch_signature;
