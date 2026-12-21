# Prism, player instances, mod synchronization and server tools

This document preserves the current DeckSplit behavior. Verify exact code before porting it. Reference source is `ref/decksplit-v043/`; user-confirmed working baseline was v0.4.0 with manual Exclusive Fullscreen. Do not silently drop later improvements.

## Prism catalog

Default root: `<executable directory>/data` for the native app (`--root`/`DECKSPLIT_ROOT` override; the legacy v0.4.3 backend run directly still defaults to `~/partydeck-minecraft`). On startup with the default root, an existing legacy `<executable directory>/partydeck-minecraft` folder is renamed to `data` when `data` does not exist, preserving Prism instances, accounts, legacy v4 state and native preferences; existing `data` wins and the legacy folder is untouched, symlinks are never followed, and explicit overrides are never migrated. Portable Prism directory: `PrismLauncher/`. Real instances are directories under `PrismLauncher/instances/` with `instance.cfg`, `mmc-pack.json`, and `minecraft/` (or `.minecraft/` if applicable). Hidden/temp instance folders such as `.tmp` are ignored without warnings. Read names from config, Minecraft/loader components from JSON, icon where available. Do not assume folder name equals display name. Resolve root safely, reject unsupported path/symlink cases with actionable message; use existing backend's actual canonical rules during migration.

Support arbitrary base modpacks, no special P1 assumption. Exclude tracked generated IDs and known generated prefix where appropriate; do not exclude an arbitrary user pack simply because its display name contains a hyphen. Duplicate display names must be disambiguated by canonical ID. Catalog rescans automatically when Prism files change (manual X rescan remains a fallback); missing components are surfaced, not silently guessed.

When Prism is not installed, guide first-time setup. Existing portable Prism was chosen because PartyDeck native integration worked with extracted files rather than Flatpak. Do not change packaging type until tested.

## Per-player identity and data

Legacy v4 state is at `decksplit-v4.json`. Base IDs and generated instance IDs are deterministic; inspect `key`, `player_id`, `ensure_player` to preserve exact byte hashing and naming logic. The stored alias in existing v4 map is the identity even if the GUI uses new UUIDs for players. Do not replace existing IDs with new UUID-derived paths. On first session, clone the base once using existing exclusions (saves, logs, screenshots, downloads, session locks, other transient files), preserve base unchanged, name clone `Base Name - Player Name`, and track it. Do not copy user's base worlds automatically. Retain player worlds/options/configs after creation, except explicit targeted overrides.

Actual game folders must be persistent, visible in the ordinary Prism UI:
```text
PrismLauncher/instances/<base ID>/minecraft/
PrismLauncher/instances/decksplit-<stable ID>/minecraft/
v4-runtime/<pack key>/<player ID>/    # private launcher data root
```

The existing backend points each runtime's `InstanceDir` to canonical instances, shares pre-warmed libraries/assets/Java via links, copies private metadata/config/account file locally, and starts Prism with unique `--dir`. This solved earlier same-window IPC, missing native library and incorrect-account problems. Do not revert to launching Prism itself independently in PartyDeck temporary game-N directories. Shared caches and shared instance listing are not full sandbox isolation; preserve the requirement to close desktop Prism before split-screen and assess race risks.

Check instance locks and same-player process state before editing. Global state lock for mutations; separate per-player lock held through entire launch. Clone only on first use; atomic publish + collision detection. If failure between creation and state commit, repair deliberately and never adopt unrelated data. Keep backups. User may independently edit clones in Prism while games closed.

## Account policy

Use legitimate existing Prism account(s). Legacy backend supports native per-instance account override (UseAccountForInstance / InstanceAccountId) and explicit `--profile` plus `--offline <name>` CLI, using supported existing eligible account and distinct offline alias. Match against actual existing account metadata format and verify CLI on installed Prism, especially version 12.0.0 baseline. Never fabricate entitlements/auth tokens or modify accounts.json to spoof ownership. Do not expose token data in GUI, IPC, logs, fixtures or repo. Runtime private account copies mode 0600; never upload them. Use exact matching account name if supplied; invalid/missing account is actionable error. Preserve original canonical account records.

Offline aliases do not guarantee authenticated server access. Do not silently disable server authentication to make clients join. Explicitly acknowledge compatible LAN/offline account environment; for public servers use appropriate legitimate accounts.

Warm-up process: base must be launched online to title screen and closed after relevant loader/version changes; optional offline test in manager. The previous missing-library error included LWJGL 3.4.3 natives, Netty and jtracy in temporary game dirs, so verify pre-warmed canonical cache accessibility and Java runtime. Don't promise fresh downloads in offline mode.

## Mod inheritance semantics

Maintain exact functional behavior of v043 `synchronize`:

- Default Inherit mode compares player's mods manifest with the last effective synchronized manifest; hashes by relative file name/path (SHA-256).
- If an inherited file is unchanged locally, base additions/changes/removals propagate.
- Local changed/new files are personal overrides; missing inherited files are tracked as exclusions. Do not overwrite local-only files. Arrays/files in .index/etc. may have shortcomings; preserve existing behavior until improvement tested.
- Independent mode skips inheritance entirely; switching back detects changes since last sync and preserves personal differences.
- Changes happen only when game is not active. Stage complete target set, validate hashes, then atomically replace mods directory and keep recoverable previous copy. Preserve state on failure; avoid partial or corrupt results. No worlds/config/saves copied from base again.
- Minecraft or modloader component changes block inherited launches until user deliberately aligns instance or switches mode. No automatic world version upgrades.
- Known limitation: JAR filename changes between versions can defeat per-file exclusions/overrides or cause duplicate mod IDs. Surface clear warning; mod-ID-aware sync/dependency inspection is later feature, not first milestone.
- Check actual player mods **after** sync, including Independent. Missing Controlify is recommended warning, not blocker. Detection uses exact `controlify` mod ID in enabled top-level JAR metadata (Fabric/Quilt JSON, Forge/NeoForge TOML tables and modern inline `mods = [...]` arrays; the maintained legacy backend also recognizes inline NeoForge metadata), not a filename substring. Disabled JARs excluded; nested mods/unsupported metadata may not detect. A readable mods directory with no matching JAR reports absent; missing/unreadable mods stays unknown. Best-effort notification and durable log.

## Fullscreen

Legacy v0.4.0 already wrote `fullscreen:true`, but it failed to fill available width on Minecraft 26.4.1. User manually verified Exclusive mode fills panels. Preserve v0.4.1 explicit modern configuration:

```properties
fullscreen:true
exclusiveFullscreen:true
```

For pre-26.1 legacy versions only set fullscreen flag; future versions verify feature detection rather than blanket version assumptions. Preserve rest of options.txt. Optional borderless and slot-size fallback exist in legacy code; do not force fallback on a previously working setup. Real hardware verification of automated exclusive mode remains pending.

## Controlify override JSON

Global file `<root>/default_controlify_profile.json` exists independently of application code. Default:

```json
{
  "generic": {
    "guide": {
      "ingame_gui_scale": 2,
      "screen_gui_scale": 2
    }
  }
}
```

Before launch, recursively merge values into existing compatible numbered `minecraft/config/controlify/profile-*.json` files after ensuring Controlify is installed. Preserve schema_version (user's known file schema 17), all unspecified fields, device config, bindings, sensitivity, gyro, rumble, etc. Explicit overrides replace scalar/array values, objects merge. Do not fabricate profiles or force a schema migration; skip invalid/incompatible/legacy one-file layouts, warn, retry next launch once Controlify creates compatible file. Back up changed profiles. Do not overwrite the user's override file during installer updates. `{}` disables enforcement; removing a key permits player-specific subsequent changes but does not restore prior values. Base instance untouched.

## Server tools (optional; do not couple to gameplay)

The user prefers dedicated Minecraft server running on another machine so Deck clients don't run integrated world simulation. Dedicated server reduces CPU/memory burden but still requires two or more JVM/render workloads and networking.

Current v043 includes:
- `generate-server-files.sh` + `serverpack.py`: selects exact base ID/name, calls official ServerPackCreator (pinned 9.5.1 and SHA-256 verified on first use; Java 21+), reads Prism's game directory with manifest one level above, generates a fresh server pack; logs beside build, fails incomplete output, no source modification.
- `deploy-server.local.sh.example`: user copies to private local script, sets remote host and path. Default rsync dry run, staging new build, optional mods-only exact mirror with backup, explicit confirmation that remote server stopped, remote-only exclusion list, empty mod list guard. World, live config and authentication are not auto-modified.
- Keep both scripts available even if gameplay UI not using them. Optional UI button to generate local server pack and open output directory is sufficient. Do not store SSH passwords, execute remote deployment without user-controlled setup, or automate ssh host validation bypass. Do not rely on fabricated server files unless real generator run verified.

References: [ServerPackCreator](https://github.com/Griefed/ServerPackCreator), [Prism Launcher](https://github.com/PrismLauncher/PrismLauncher), [Controlify](https://github.com/isXander/Controlify). Local legacy source is the behavior reference. Current tool generation/deploy was tested with mock subprocesses, not a real remote machine.
