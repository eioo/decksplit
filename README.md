# DeckSplit native — M5 bridge/session preparation and automatic Prism Launcher install

Original native Rust/Rune lobby for split-screen Minecraft on Steam Deck. **M5 adds a maintained
explicit-player bridge over the legacy v0.4.3 backend, a session coordinator that invokes one bridge
per isolated Gamescope/Bubblewrap slot, and live Play preparation/cancel/return in the app.** M0–M4
behavior is preserved. The app no longer treats live Play as simulation-only: in live mode Play
validates the explicit players/devices/server, prepares isolated slots, streams bridge events and
warnings, supports cancellation and clean return, and shows failures without leaving owned slots
running. Fixture/synthetic Play remains a deterministic simulation.

**Automatic Prism Launcher setup (post-M5):** on first live start (or whenever the managed
`PrismLauncher/` folder/executable is missing), the app checks the latest stable Prism Launcher
GitHub release, downloads the x86-64 Linux Qt6 portable archive in a background worker, verifies the
upstream asset size and `sha256:` digest when supplied, and extracts it safely into
`<root>/PrismLauncher/`. Progress is shown in the pack strip (and catalog details in the picker and
Settings); failures show a clear reason and a Retry install action in the pack strip, and success
automatically rescans the catalog. Existing files under
`PrismLauncher/` (for example `instances/`) are preserved when repairing missing runtime files; the
installer rejects symlinked/unsafe targets and unsafe archive paths/symlinks and never overwrites an
existing installation. `--no-prism-install` or `DECKSPLIT_NO_PRISM_INSTALL=1` disables automatic and
manual installer actions for deterministic offline/headless runs. No Prism Launcher binary is
bundled or redistributed.

**Follow-up fixes (post-M5):** the native app now reads exact Controlify mod IDs from enabled
top-level Fabric/Quilt JSON and Forge/NeoForge TOML metadata (including modern inline
`mods = [...]`), so the local real `controlify-4.1.0-mc26.4-universal.jar` is detected instead of
triggering a false missing-Controlify warning; a readable mods directory with no matching JAR
reports absent, while a missing/unreadable mods directory stays unknown. Controller **Start**
quick-connects the pressed connected unowned controller to the first player without a connected
controller (Unassigned/Disconnected, in player order), persists remembered bindings, never hijacks
an assigned controller, capture modal or active session, and controller input/navigation is paused
while the app window is unfocused. Default Play uses Gamescope+KWin when available and otherwise
falls back automatically to direct Bubblewrap windows without KWin (with a logged warning);
explicit `--runtime-display gamescope` stays strict. In SteamOS Gaming Mode (`XDG_CURRENT_DESKTOP=gamescope`)
the app automatically re-execs inside a nested full-screen `kwin_wayland` session so the KWin DBus
split-screen script is available; no extra launch arguments are needed (`--kwin` remains supported,
and `DECKSPLIT_KWIN_NESTED=1` guards against recursive wrapping). The default managed root is now
`<executable dir>/data`, and an existing `<executable dir>/partydeck-minecraft` root is renamed to
`data` on startup when `data` does not exist, preserving all Prism/player/preference files.
Live mode also watches catalog-relevant filesystem metadata (root/Prism/instances, instance configs
and mods, icons, executable and legacy v4 state) and automatically rescans when something changes,
without needing a separate Refresh button. The lobby catalog status section was removed; catalog
details remain available in the pack picker, Settings and readiness Details, while Install
Prism/Retry stays in the pack strip when needed. Controller X remains an optional manual rescan
shortcut. The maintained v4 backend also self-heals per-player `v4-runtime` shared-directory
duplicates (`java`, `libraries`, `assets`) by merging identical contents into the canonical
`PrismLauncher/` directory and replacing the duplicate with a symlink, avoiding the
`Unexpected runtime directory` failure after Prism downloads Java on first launch; conflicting
files are reported without being overwritten. The native catalog now renders real Prism modpack
icons (PNG, JPEG, SVG and WebP from `PrismLauncher/icons/` via `iconKey`), defaults every safe
instance to Minecraft fullscreen (`fullscreen:true` plus `exclusiveFullscreen:true` on modern
Minecraft, preserving valid options, seeding from modpack defaults/known data version and marking
`startedCleanly:true` so Minecraft does not reset fullscreen after interrupted startups; applied
when instances are enabled/prepared and by a one-time live sync at startup),
and keeps instances that Prism has never launched visibly read-only setup blockers: Play stays
disabled and an error appears next to readiness until the instance is launched once in Prism
Launcher. Started state comes from Prism launch-time markers or game logs; config/options files
alone do not count. The pack picker now offers `Export .mrpack` beside `Done`, using Prism's
matching cached original archive when available or rebuilding/generating a safe archive under
`<root>/exports/` without modifying instance files; fixture/synthetic previews simulate the action
and log that no file access occurs. The server-address text input uses centered, vertically centered
text/placeholder styling, and the live-mode header no longer shows a "Live Prism" chip (the fixture
preview keeps its fixture-mode chip).

Host verification uses temporary fixture roots, a fake Prism executable, a fake `java` process and
explicit direct-bwrap slots; no real Minecraft/Java session was launched on this host. Real
PrismLauncher accounts/fullscreen, physical Steam Deck/controllers, Gamescope/KWin, per-player Java
lock and two-client gameplay remain pending hardware validation. No device grabs, permission
changes or global key injection were added.

## What exists

- `crates/decksplit-core` — pure reducer, fixture/catalog model, controller assignment/conflict
  rules, alias/server validation, layout geometry, pure controller navigation state machine
  (deadzone/repeat/edge detection), matching confidence/attention helpers and geometry tests.
  No Rune/OS/process/global state.
- `crates/decksplit-platform` — read-only Linux controller discovery and input: bounded path-safe
  sysfs scanning, physical-parent grouping (gamepad primary plus keyboard/mouse/hidraw/js
  siblings), virtual/Steam Input duplicate classification, streaming SHA-256 opaque fingerprints
  (domain `decksplit-controller-v1`: serial/MAC-like unique at confidence 100, USB port + model
  fallback at 60, no reliable identity -> weak model hint never auto-bound), labeled replay fixtures
  and read-only nonblocking evdev decoding. No grabs, permission changes or global key injection.
- `crates/decksplit-prism` — pure Rust read-only Prism catalog + native preferences + Prism
  auto-installer: root resolution (`--root` > `DECKSPLIT_ROOT` > `<executable dir>/data`) with
  non-destructive migration from legacy `<executable dir>/partydeck-minecraft`,
  portable Prism executable detection, `instance.cfg`/`mmc-pack.json` parsing, safe icon checks,
  exact mod-ID Controlify metadata detection (enabled top-level JARs: Fabric/Quilt JSON,
  Forge/NeoForge TOML tables and inline `mods` arrays), metadata-only catalog watch signature for
  automatic rescans, generated/legacy clone exclusion,
  duplicate-name disambiguation, deterministic sorting and locked/fsynced/atomic
  `decksplit-native.json` schema 1 persistence. Hidden/temp folders in `instances/` (for example
  Prism's `.tmp`) are ignored silently. M3 remembers players and
  opaque controller bindings with friendly disconnected labels; invalid/future/unsupported prefs
  files are reported and never overwritten. Duplicate bindings for different players are kept so
  core surfaces a conflict rather than silently sharing input. The post-M5 installer parses GitHub
  releases JSON (`ureq`/rustls), selects a unique stable x86-64 Linux Qt6 portable `.tar.gz`,
  streams download progress while hashing SHA-256, verifies size/digest, validates archive paths
  and symlink targets before extraction (`flate2`/`tar`), chooses the shallowest executable and
  atomically renames fresh installs or safely merges missing runtime files while preserving user
  data in an existing `PrismLauncher/`.
- `crates/decksplit-runtime` — Rune-independent runtime extracted from PartyDeck `v0.8.7-f` with
  attribution: pure Gamescope/Bubblewrap command and environment planner (`-W/-H`, `--backend=sdl`,
  `--display-index`, KBM flags, `--die-with-parent`, `--dev-bind / /`, `--tmpfs /tmp`,
  `--tmpfs /dev/input`, assigned evdev/js sibling binds, masked hidraw `/dev/null` binds, SDL env,
  excluding Proton/UMU/Goldberg/Steam runtime overlays), dependency/executable/cwd/stale-device
  validation before spawn, KWin split-screen script assets copied verbatim with MIT provenance and
  DBus/Gaming Mode command planning, owned process-group supervision (SIGTERM, grace wait, SIGKILL
  only owned groups, reverse cleanup, bounded reaping, sanitized logs), `decksplit-runtime-cli`,
  harmless `decksplit-slot-probe`, and M5 `src/session.rs` + `decksplit-session-cli` session
  planning/validation and owned-slot coordinator. The coordinator builds one bridge command per
  slot and parses only allowlisted schema-1 bridge events.
- `backend/` — maintained copy of the v0.4.3 legacy backend (`decksplit4.py`, helpers, tests;
  `ref/` untouched and never a runtime dependency). Old legacy `decksplit4.py launch`/manager and
  27 legacy tests remain intact. `backend/bridge.py` is the new explicit-player bridge:
  validated base ID/alias/server/optional existing Prism account, no PartyDeck profile/HOME
  inference, no handler/`.pd2` requirement for the native flow, persistent legacy
  `decksplit-<hash>` clone IDs, per-player `flock` held through actual Java exit, no credentials
  in events/logs, and line-delimited schema-1 JSON events on stdout (`prepared`, `starting`,
  `child_started`, `exited`, `error`). See `backend/BRIDGE-PROTOCOL.md` and `backend/README.md`.
  Legacy `decksplit.py` remains an exception above 500 lines (verbatim legacy launch parity);
  new bridge code lives separately in `bridge.py`.
- `crates/decksplit-app` — native Rune UI: live catalog/controller workers, remembered/replay
  assignments, navigation, capture modal, settings/logs/about, pack picker, layout/server
  preflight, Open Prism (detected portable executable only), automatic Prism install progress /
  failure / Retry UI, automatic catalog watcher rescans (lobby status section and Refresh buttons
  removed), and M5 live Play: explicit validation of players/controllers/server,
  isolated-slot preparation, bridge event/warning display, cancellation with owned-group stop,
  automatic clean return to lobby, and a failure screen with Return to lobby. The background Prism
  install worker starts once automatically when live scan finds no usable portable executable,
  reports phase/progress (release lookup, download, checksum verify, extraction), rescans on
  success and exposes `--no-prism-install`/`DECKSPLIT_NO_PRISM_INSTALL=1` for offline tests. Live
  session logs go to `<root>/v4-logs/decksplit-session`; bridge events/logs exclude raw device
  paths/account tokens. `--bridge`/`DECKSPLIT_BRIDGE` selects the bridge script;
  `--runtime-display direct|gamescope` (or `DECKSPLIT_RUNTIME_DISPLAY`) selects direct-bwrap test
  mode or the production Gamescope+KWin plan; without an explicit flag, missing Gamescope falls
  back to direct-bwrap with a warning, while explicit `gamescope` stays strict. Start quick-assigns
  the pressed unowned controller to the first player without a connected controller; controller
  input is ignored while the window is unfocused. Fixture mode and synthetic scenes remain
  simulation-only with no network or file access; default mode remains the self-contained fixture
  lobby.
- `fixtures/lobby.json` — synthetic packs/players/controllers (embedded; no runtime `ref/`
  dependency).
- `fixtures/prism-root/` — synthetic Prism root for tests/local demos (duplicate names, icons,
  renamed base, generated/legacy clones, malformed instance, harmless executable stand-in). Copy it
  to a temporary directory before live runs so repository fixtures stay untouched.
- `fixtures/controllers/` — labeled replay JSON for live/hotplug/reorder/conflict/port-fallback/
  Bluetooth/virtual-duplicate coverage (metadata only; no device access). Copy before rewriting.
- `scripts/headless/` — reproducible Rune headless scene renderer, 92 scripted interaction checks
  (73 fixture/synthetic + 19 live `--root`) and 46 scenes (including synthetic `live-preparing`,
  `live-running`, `live-failed`, `catalog-installing` and `catalog-install-failed` previews).
  Live headless runs pass `--no-prism-install` so missing-root cases stay deterministic and offline.
- `scripts/runtime_smoke.py` — local M4 direct-bwrap smoke checks writing evidence to gitignored
  `artifacts/m4/final/`.
- `scripts/session_smoke.py` — local M5 session-coordinator smoke: two isolated direct-bwrap slots
  running the actual maintained bridge with explicit aliases Kalle/Alina, a fake Prism executable
  launching a fake `java` process, synthetic evdev isolation, Controlify warning propagation,
  structured events/exits, distinct legacy player IDs, no handlers/PartyDeck, no token leakage, plus
  clean cancellation of owned groups. Evidence goes to gitignored `artifacts/m5/final/`.
- `docs/` — supplied design/handoff docs plus `REFERENCE-FINDINGS.md`, `BUILD.md`, `PROGRESS.md`.
- `ref/` — read-only reference checkouts/snapshots (ignored by git, never modified at runtime).

## Quick start

```bash
cargo build -p decksplit-app --locked
cargo build -p decksplit-runtime --locked      # runtime CLI, session CLI + harmless slot probe
./target/debug/decksplit-app                  # interactive fixture lobby (no device/file access)
cp -a fixtures/prism-root /tmp/decksplit-m5-root
./target/debug/decksplit-app --root /tmp/decksplit-m5-root \
  --controllers-fixture fixtures/controllers/m3-live.json \
  --runtime-display direct                    # live catalog/controllers + host bridge preview
cargo test --workspace --locked               # 121 passed, 1 ignored real-GitHub install test
cargo test -p decksplit-prism --test install installs_latest_prism_from_github -- --ignored --exact
(cd backend && python3 -m unittest -v test_bridge test_v4 test_serverpack)  # 38 tests
python3 scripts/headless/run.py               # 92 scripted headless checks
python3 scripts/headless/scenes.py            # 141 scene PNG/tree artifacts (46 scenes)
python3 scripts/runtime_smoke.py              # M4 direct-bwrap isolation/cancellation/forced cleanup
python3 scripts/session_smoke.py              # M5 two-slot bridge session/cancellation
```

The headless `run.py` live cases pass `--no-prism-install` automatically; the ignored install test
downloads the current latest Prism Launcher portable archive from GitHub and verifies extraction
into a temporary root. Do not leave automatic install enabled in offline deterministic tests.

Live-mode example without touching repository fixtures:

```bash
cp -a fixtures/prism-root /tmp/decksplit-m5-root
DECKSPLIT_ROOT=/tmp/decksplit-m5-root ./target/debug/decksplit-app \
  --controllers-fixture fixtures/controllers/m3-live.json
```

By default the native app puts its managed root next to the executable as
`<executable dir>/data`. If an older default `<executable dir>/partydeck-minecraft` exists and
`data` does not, startup renames it to `data` in place so existing Prism instances, accounts,
v4 state and native preferences are preserved; if both exist, `data` is used and the legacy folder
is left untouched. Explicit `--root`/`DECKSPLIT_ROOT` overrides never migrate and an older
home-directory root can still be selected with `--root ~/partydeck-minecraft` or
`DECKSPLIT_ROOT=~/partydeck-minecraft`. The legacy v0.4.3 backend remains independently runnable
with its historical `~/partydeck-minecraft` default.

On a fresh root without `PrismLauncher/PrismLauncher` (for example `--root /tmp/new-root`), live mode
automatically downloads/extracts the latest stable Prism Launcher portable release into
`<root>/PrismLauncher/`, then rescans. Pass `--no-prism-install` (or set
`DECKSPLIT_NO_PRISM_INSTALL=1`) to disable that network install and show the normal missing-Prism
state instead.

Without `--controllers-fixture` (or `DECKSPLIT_CONTROLLERS_FIXTURE`), live mode reads host Linux
sysfs and read-only nonblocking evdev nodes; it never grabs devices or changes permissions. Live
Play defaults to the `backend/bridge.py` candidate path in the repository/deployed layout; override
with `--bridge PATH` or `DECKSPLIT_BRIDGE=PATH` when testing another maintained bridge copy.

Runtime/session dry runs and harmless local tests (no real Minecraft/Java/Prism account launch):

```bash
./target/debug/decksplit-runtime-cli --display gamescope --dry-run   # plan only; fails early if gamescope absent
./target/debug/decksplit-runtime-cli --display direct \
  --screen 1280x800 --layout top-bottom --slots 2 \
  --duration-ms 80 --out artifacts/m4/final/runtime
./target/debug/decksplit-session-cli --root /tmp/decksplit-m5-root --base-id foo \
  --player Kalle=target/tmp/event-a.bin:/dev/input/event41 \
  --display direct --dry-run
python3 scripts/session_smoke.py
```

`--display direct` is an explicit local host-test backend using Bubblewrap without nested displays;
configured panel dimensions are metadata passed to the probe. Gamescope/KWin DBus/Gaming Mode
integration is planned and validated by contract tests only on this host, not executed. See
`docs/BUILD.md` for exact commands, environment requirements, headless flags/artifacts and review
checklist; `docs/PROGRESS.md` for milestone status; `docs/REFERENCE-FINDINGS.md` for the pinned
Rune/PartyDeck/v0.4.3 audit and hardware gaps. Generated `artifacts/` and `target/` stay out of git
(`--scale 1` artifacts are exact logical pixels at 1280×800, 1280×720 and 800×600).

## Controls and scope

- Keyboard: Tab/Shift+Tab move focus, Enter/Space activate, arrows move within controls, Escape
  closes modals, cancels preparation or requests session stop. Mouse is supported. Visible focus
  rings and compact 800×600 focus auto-scroll are included.
- Controller (live mode, when connected): D-pad/left stick move focus, A/confirm, B/back,
  X/refresh in main/picker context, and Start connects the pressed controller to the first player
  without a connected controller (Unassigned/Disconnected in player order) when no modal or
  session is active. Start never steals an assigned controller or interrupts assignment capture;
  navigation is dispatched as app-level Rune focus/semantic actions, not OS key injection, and
  controller input/navigation is ignored (with queued input cleared) while the app window is
  unfocused. Live Assign waits for a deliberate new button press; held/repeat/release and taps on
  status rows cannot capture or confirm.
- Prism scanning stays read-only. Automatic Prism install is the only network action and only runs
  in live mode when the portable executable is missing; it downloads only from the official
  `https://github.com/PrismLauncher/PrismLauncher/releases` asset URLs selected by the parser,
  verifies the advertised size and optional SHA-256 digest, and leaves existing user instances/files
  intact when repairing a `PrismLauncher/` folder. Fixture/synthetic scenes and disabled-install
  live runs never contact the network. Legacy v4 state and Prism metadata are never modified by
  catalog scans or controller discovery. Live Play delegates explicit-player preparation/launch to
  the maintained bridge, which may update legacy v4 state and player instances within the managed
  root to maintain v4 compatibility; no manual PartyDeck handler/.pd2 setup is required for the
  native flow. `Open Prism` launches only a detected portable Prism executable.
- Controller evidence is stored only as opaque local SHA-256 fingerprints and friendly labels; raw
  serials, Bluetooth MACs and device paths are never persisted or logged. Virtual/Steam Input
  duplicates are ignored to prevent double slots; identity-less controllers always require
  deliberate capture and are session-only/never auto-bound.
- In live mode, Play prepares isolated slots and launches one maintained bridge process per slot;
  cancellation stops only owned process groups and returns to the lobby after cleanup. Controlify
  absence warns but does not block launch. Fixture/synthetic Play remains simulation-only and is
  labeled as such.
- Known limitations: no physical Steam Deck/real controller or real Prism/Minecraft account
  validation yet; real hardware discovery/hotplug/capture/navigation remains pending; Controlify
  metadata detection reads enabled top-level JARs only (disabled JARs excluded, nested/unsupported
  metadata may stay unknown or absent) and host-verified detection used the local real Controlify
  JAR; release builds lack Rune headless tooling
  flags (use debug for headless evidence); upstream `ref/rune` workspace `hello` smoke remains
  environment-blocked; `gamescope` is absent on the verification host so Desktop/Gaming Mode
  nested-display panels, KWin DBus script loading and focus/return flow are exercised only as
  plan/contract tests locally. App live success is not headless-scripted against a deterministic
  synthetic event node; session success is verified by runtime/session tests and
  `scripts/session_smoke.py`, while app live headless checks cover deterministic failure/dismiss.
  Automatic Prism install has host-verified real GitHub download (`installs_latest_prism_from_github`
  ignored test and a temporary live missing-root headless run); it does not yet verify Prism's own
  first-run instance creation, and offline/upstream API changes surface as a Retryable install
  failure. Download size/hash verification relies on GitHub release JSON metadata when supplied.
- Hardware validation (Steam Deck Desktop/Gaming Mode, built-in + external controllers, real Prism
  root/instances, Gamescope/KWin, bridge accounts/Minecraft launch/two-client play) is pending and
  listed in `docs/PROGRESS.md`.

## License

DeckSplit source is MIT (`LICENSE`). Preserved reference notices and provenance are in
`THIRD_PARTY_NOTICES.md` and `docs/REFERENCE-FINDINGS.md` (including the maintained backend copy
provenance in `backend/README.md`). Prism Launcher is downloaded at runtime from its official GitHub
releases and is not bundled; new downloader crate licenses (`ureq`, rustls/aws-lc-rs, flate2, tar
and their locked dependencies) are recorded via `Cargo.lock` and `THIRD_PARTY_NOTICES.md`.
