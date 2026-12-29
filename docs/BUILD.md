# Building and testing DeckSplit (M0–M5 plus automatic Prism install)

## Scope and environment

DeckSplit is a Rust workspace targeting x86-64 Linux (SteamOS/Steam Deck in later hardware
testing). M0–M4 established the reference audit, native Rune fixture lobby, read-only Prism catalog
and native preferences, live read-only controller discovery/navigation, and the Rune-independent
`decksplit-runtime` Gamescope/Bubblewrap planner with owned process supervision. M5 adds:

- a maintained copy of the v0.4.3 legacy backend under `backend/` (not `ref/`) with the new
  explicit-player `bridge.py` and schema-1 JSON events;
- Rune-independent M5 session validation/planning and `decksplit-session-cli`, invoking the bridge
  inside each isolated runtime slot using the same `SessionSupervisor`;
- app live Play preparation/launch/cancel/clean return/failure UI, while fixture/synthetic Play
  stays simulation-only.

Post-M5 adds automatic/manual latest stable Prism Launcher portable installation in live mode when
`<root>/PrismLauncher/PrismLauncher` (or `prismlauncher`) is missing: official GitHub release lookup,
size/optional SHA-256 verification, streaming download, safe archive validation/extraction, progress
and retryable failures, and preservation of existing user files in `PrismLauncher/`.

Post-M5 follow-up fixes add: exact mod-ID Controlify metadata detection for enabled top-level
Fabric/Quilt JSON and Forge/NeoForge TOML JARs; controller Start quick-connect to the first
available player (no hijacking of assigned controllers/capture/modals/sessions); controller input
gating while the window is unfocused; default Gamescope-to-direct-Bubblewrap fallback when
`gamescope` is missing (explicit `--runtime-display gamescope` stays strict); and the default managed
root `<executable dir>/data` with non-destructive startup migration from an existing
`<executable dir>/partydeck-minecraft`.

Host verification uses temporary fixture roots, fake Prism/Java executables, synthetic evdev
files and explicit direct-bwrap slots. No real Minecraft/Java session, real Prism account, Steam
Deck/controller, Gamescope/KWin Desktop/Gaming Mode flow or physical input was validated. Real
latest-Prism download/extraction into a temporary root was verified against GitHub by the ignored
install test and a live headless missing-root run; Prism's own first-run/account/Minecraft launch
remains unvalidated. The app never grabs devices, changes permissions, injects global key events or
modifies `ref/` or repository fixtures. Live Play delegates explicit-player preparation/launch to the
maintained bridge, which may update legacy v4 state/player instances inside the managed root for
compatibility; read-only scans/discovery never create a missing root, while the enabled live Prism
installer may create `<root>/PrismLauncher` when repairing a fresh root. Deterministic headless/live
tests pass `--no-prism-install` so they stay offline. Runtime/session CLI evidence goes only to
requested/--out paths; generated `artifacts/` is gitignored.

- Toolchain: `rust-toolchain.toml` pins Rust `1.99.1` with `clippy` and `rustfmt`. The verified
  host used `rustc 1.99.1` / `cargo 1.99.1` on CachyOS Linux `7.3.9-2-cachyos` x86_64.
- Rune pin: `Cargo.toml` pins `rune` to
  `https://github.com/anomalyco/rune` rev `711cf8162f4dd167c7c3a6d05b51ddc24c245e5d`; all Rune
  crates resolve through that single git URL/rev. `Cargo.lock` is committed.
- Prism/PartyDeck references: M0 audit read local checkouts in `ref/` only. Do not edit them;
  `ref/` remains untouched and is not a runtime dependency.
- Dependencies: workspace uses cached `serde`/`serde_json` and `libc 0.2` (`decksplit-platform`
  read-only nonblocking evdev fcntl; `decksplit-runtime` uses `libc` for owned process-group
  signalling). M5 added the path dependency `decksplit-app` → `decksplit-runtime`. The post-M5 Prism
  installer adds `ureq 3.6` (default rustls/aws-lc-rs provider + webpki-roots), `flate2`, `tar 0.4`
  and path dependency `decksplit-prism` → `decksplit-platform` for streaming SHA-256. No framework
  switch; `Cargo.lock` is committed and all checks run with `--locked`. Host M5 checks also need
  `python3` and the maintained backend under `backend/` (stdlib only).
- M4/M5 host tools: local direct-bwrap checks require `bwrap` (Bubblewrap); the runtime probe
  optionally uses `xdpyinfo` to report actual display dimensions when available. `gamescope` is
  required only for `--display gamescope` (absent on the verified host; `--display gamescope`
  fails before spawn with exit code 2). KWin assets are embedded and its DBus/Gaming Mode commands
  are planned but never executed by tests; `kwin_wayland`/`qdbus6` need not be present for checks.
- M5 host caveat: the verification host had an unrelated desktop `prismlauncher` running, so the
  real bridge correctly refuses launch while a desktop Prism is open. Session tests/smoke use a
  temporary bridge wrapper that only patches `v.desktop_prism_closed = lambda root: None`; the real
  bridge keeps its production guard. No real Minecraft/Java launch was attempted.
- Native Linux window/GPU requirements: Rune's README lists runtime libraries `libxkbcommon`,
  `libwayland-client` (and Mesa/Vulkan drivers for GPU rendering). Headless `--snap`/`--tree`
  runs require no display server; this host rendered through Vulkan RADV. Do not install system
  packages with sudo as part of these instructions; use a workstation that already has required
  runtime libraries or document a missing dependency instead.
- Network is needed on a fresh machine to fetch the pinned Rune git revision and crates; a warmed
  Cargo cache or offline vendoring can be used later. No framework substitution is intended. At
  runtime the only network action is the live-mode Prism installer (official GitHub releases only);
  disable it with `--no-prism-install` or `DECKSPLIT_NO_PRISM_INSTALL=1` (or any non-`0` value) for
  offline/deterministic runs. The real-GitHub ignored test needs network access.

## Baseline reference checks (read-only)

From the repository root:

```bash
git -C ref/rune status --short
git -C ref/rune rev-parse HEAD
git -C ref/partydeck status --short
git -C ref/partydeck rev-parse HEAD
git -C ref/partydeck describe --tags --always
git -C ref/partydeck submodule status
cd ref/decksplit-v043 && python3 -m unittest -v
```

Verified on 2026-12-20: Rune clean at `711cf8162f4dd167c7c3a6d05b51ddc24c245e5d`; PartyDeck clean
at `v0.8.7-f` (`f5168d47f6254d04127fbbcc4d5fd385e44bf24b`), gamescope submodule uninitialized at
`55626e9554b1aa88aa90ff9d9a761a2aeb931ab6`; legacy suite **27 tests OK** (fixture/mock tests).
The upstream `ref/rune` workspace `hello` smoke attempt is blocked before build by the unrelated
`psychoscript` git dependency/global SSH URL rewrite; see `docs/REFERENCE-FINDINGS.md` for exact
command and error. Do not patch `ref/rune` or global git config to work around it.

## Workspace checks

Run from the repository root:

```bash
cargo fmt --all -- --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --workspace --locked
cargo build --workspace --release --locked
cd backend && python3 -m unittest -v test_bridge test_v4 test_serverpack && cd ..
```

Expected/verified M5 + post-M5 results:

- `cargo fmt --all -- --check`: clean.
- `cargo test --workspace --locked`: **121 passed, 1 ignored** (24 suites) — app 18 (M1–M5 tests
  plus 3 `catalog_install` tests and Start quick-assign, assignment-capture precedence and window
  focus gating tests); core 43 (17 unit, 21 `tests/state.rs` including quick-assign/never-steal,
  5 `tests/matching.rs`); platform 12 (7 unit including streaming SHA-256 chunk boundary, 5
  fixture replay); prism 27 passed + 1 ignored (4 release-parser unit, 7 catalog, 6 preferences,
  4 root resolution/migration, 1 Controlify metadata, 5 installer integration tests, and 1 ignored
  real-GitHub download/extract test); **21 `decksplit-runtime`** (3 `process` unit, 7
  `tests/plan_contract.rs`, 2 `tests/isolation.rs`, 5 `tests/supervision.rs`, **4
  `tests/session.rs`**). App session tests also cover Gamescope fallback selection versus strict
  explicit `gamescope`.
- `cargo test -p decksplit-prism --test install installs_latest_prism_from_github -- --ignored --exact`:
  **1 passed** against live GitHub (verified 2026-12-21: latest observed release 12.0.0, portable
  archive 54,091,075 bytes, SHA-256 `2a3e849fa41c1b19721c13d8b9a4058eb883ba75bcd8986982811fbb5b4390bb`,
  extracted into a temporary root and removed afterward). This network test is intentionally ignored
  in the normal workspace run.
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: clean, no issues.
- `cargo build --workspace --locked`: debug binaries include `target/debug/decksplit-app`,
  `decksplit-runtime-cli`, `decksplit-slot-probe`, `decksplit-session-cli`.
- `cargo build --workspace --release --locked`: verified release build. Rune's headless CLI flags
  (`--snap`, `--tree`, `--script`, `--list-scenes`) are present in debug builds; release builds
  require Rune's `tooling` feature. Use the debug binary for headless checks/artifacts.
- `cd backend && python3 -m unittest -v test_bridge test_v4 test_serverpack`: **38 tests OK**
  (9 explicit-player bridge tests + 29 maintained legacy launch/runtime/server-pack tests).

To run the app interactively on a desktop session:

```bash
./target/debug/decksplit-app
# or
./target/release/decksplit-app
```

The app opens a native Rune window (`DeckSplit — M5 isolated Minecraft session`) at 1280×800
logical pixels, minimum size 720×540. Default mode preserves the fixture/catalog/controller/
session-preview scenes with no I/O. Use Tab/Shift+Tab/arrow keys, Enter/Space and Escape; mouse
works too. Live controller navigation uses D-pad/left stick move, A confirm, B back, X refresh
through app-level Rune focus/semantic actions; it does not inject OS key events or grab devices.
Start quick-connects the pressed unowned connected controller to the first player without a
connected controller (Unassigned/Disconnected in player order); input/navigation is ignored while
the app window is unfocused and resumes on focus.

## Live catalog, controllers and live Play (M2/M3/M5)

`--root PATH` overrides `DECKSPLIT_ROOT`, which overrides the default managed root
`<executable directory>/data` (the managed root folder sits next to the running app binary; if the
executable path is unavailable it falls back to `./data`). On the default root, if the legacy
`<executable directory>/partydeck-minecraft` exists and `data` does not, startup renames the legacy
folder to `data` in place so existing Prism instances, accounts, v4 state and native prefs remain
intact; if both exist `data` wins and the legacy folder is left untouched. Symlinks are never
followed and explicit overrides are never migrated. Existing home-directory roots are still usable
via `--root ~/partydeck-minecraft` or `DECKSPLIT_ROOT=~/partydeck-minecraft`; the legacy v0.4.3
backend run directly keeps its historical `~/partydeck-minecraft` default. Catalog Controlify
status is derived from exact `controlify` mod IDs in enabled top-level mod JAR metadata
(Fabric/Quilt JSON, Forge/NeoForge TOML tables and inline `mods` arrays), not filenames; readable
mods without it report absent and missing mods stays unknown. Managed paths are
`<root>/PrismLauncher` (portable executable
`PrismLauncher`/`prismlauncher`), `<root>/PrismLauncher/instances`, native preferences
`<root>/decksplit-native.json`, legacy state `<root>/decksplit-v4.json` and session logs
`<root>/v4-logs/decksplit-session`. Live mode scans the catalog in a background worker with
generation/root tokens, shows base packs only (excluding generated `decksplit-*` IDs and legacy
v4 registered player IDs), ignores hidden/temp instance folders such as Prism's `.tmp` silently,
accepts per-pack layout/server and global last-pack edits, and `Open Prism` launches only a
detected portable executable. A periodic metadata-only watch signature (750 ms poll via Rune
keyed wake) covers root/Prism/instances folders, `instance.cfg`, `mmc-pack.json`, mod JAR metadata,
icons, executable candidates and `decksplit-v4.json`; any change triggers an automatic rescan
while scans/installs are not already running. Hidden temp folders are ignored and directory
mtime/ctime alone never triggers rescans. The lobby catalog status section and visible Refresh
buttons were removed; Install Prism/Retry remains in the pack strip, catalog details stay in the
pack picker/Settings/readiness Details, and controller X still performs an optional manual rescan.

When a live scan finds no usable portable executable, the app automatically starts one background
Prism install unless `--no-prism-install` or `DECKSPLIT_NO_PRISM_INSTALL=1` (any non-`0` value) is
set. The installer:

- queries `https://github.com/PrismLauncher/PrismLauncher/releases`, selects the newest stable
  non-draft/non-prerelease tag with exactly one matching x86-64 Linux Qt6 portable `.tar.gz`
  (`PrismLauncher-Linux-(x86_64-)?Qt6-Portable-*.tar.gz`, case-insensitive; rejects `999999`,
  ambiguous assets, non-official download origins, invalid/unsafe names and missing size metadata);
- downloads in the background with progress (release lookup, download bytes/percent, SHA-256 verify,
  extraction), checks the advertised asset size and verifies `sha256:` when provided in release
  metadata;
- validates every archive path and symlink target (no absolute/traversal/special-file entries or
  symlink escapes) before extracting to staging, chooses the shallowest executable
  `PrismLauncher`/`prismlauncher`, rejects symlinked/malformed managed roots/targets, and atomically
  renames a fresh install into `<root>/PrismLauncher`; an existing target without an executable is
  safely merged with skip-existing semantics so `instances/`, configs and overrides are preserved;
- reports failures with a reason and a `Retry install` action in the pack strip (also `Install
  Prism` in the pack picker/Settings when applicable), and rescans on success.

Fixture/synthetic modes never touch the network; synthetic `catalog-installing` and
`catalog-install-failed` scenes simulate progress/failure and the retry key only logs that no
network/file access occurs. Read-only scan/prefs behavior is unchanged: scanning/saving never
creates a missing root; only the enabled live installer creates `<root>/PrismLauncher` (and parent
root directories) when missing.

Controller source selection in live mode: `--controllers-fixture PATH`,
`--controllers-fixture=PATH` or `DECKSPLIT_CONTROLLERS_FIXTURE=PATH` replays labeled JSON fixture
data reloaded by the background worker for hotplug simulation. Without one, live mode reads host
Linux sysfs metadata and opens physical controller evdev nodes read-only/nonblocking. Replay and
host modes ignore virtual/Steam Input duplicates for slot matching, persist only opaque SHA-256
fingerprints and friendly labels, and never grab devices or change permissions.

Live Play configuration:

- `--bridge PATH` or `DECKSPLIT_BRIDGE=PATH` selects the maintained `bridge.py`; otherwise the app
  uses its candidate paths (repository/deployed `backend/bridge.py`).
- `--runtime-display gamescope|direct` or `DECKSPLIT_RUNTIME_DISPLAY=gamescope|direct` selects the
  planned display backend. Default/automatic is Gamescope+KWin when `gamescope` is found; if it is
  missing, default Play falls back to direct Bubblewrap without KWin and logs/announces a warning.
  Explicit `gamescope` remains strict and fails with the missing dependency, while `direct` is the
  explicit local host-test backend that disables KWin and uses Bubblewrap without nested displays.
- Live Play validates explicit active players/controllers, aliases, server (including empty string
  forcing manual LAN), account/device paths and layout through the shared runtime session planner.
  It invokes one bridge `launch-player` per isolated slot. Controlify absence warns but does not
  block. Cancel/Escape stops only owned process groups; successful/cancelled sessions auto-return
  to lobby; failures show a cleanup/error screen with Return to lobby. Bridge events/logs exclude
  raw device paths/account tokens.
- Fixture mode and synthetic scenes (`live-preparing`, `live-running`, `live-failed`) remain
  simulation-only and do not spawn anything.

Use a temporary copy of the synthetic fixture root (and any controller fixture rewritten for
hotplug) for any live run that may save preferences or exercise Open Prism; never point live runs
at repository fixtures directly:

```bash
cargo build -p decksplit-app --locked
cp -a fixtures/prism-root /tmp/decksplit-m5-root
DECKSPLIT_ROOT=/tmp/decksplit-m5-root ./target/debug/decksplit-app \
  --controllers-fixture fixtures/controllers/m3-live.json
# or explicit root and host-test display:
./target/debug/decksplit-app --root /tmp/decksplit-m5-root \
  --controllers-fixture fixtures/controllers/m3-live.json --runtime-display direct
```

The synthetic Prism root contains duplicate display names (`fabulously-optimized-main` /
`fabulously-optimized-copy`), a NeoForge pack (`tekkit-main`), a renamed base (`renamed-base`), a
generated clone (`decksplit-generated-1`), a legacy-registered clone (`legacy-player-pack`), an
invalid `mmc-pack.json` (`invalid-json`) and a harmless executable stand-in
(`PrismLauncher/PrismLauncher`, `exit 0`). See `fixtures/prism-root/README.md`. Controller
fixtures under `fixtures/controllers/` are metadata-only replay data and never open devices.
Missing root, missing Prism executable, installing progress/failure/retry, missing instances,
stale last pack, invalid instance, invalid/future/unsupported native prefs, conflicts, port
fallback, ambiguity, virtual duplicates and M5 session failure/dismiss are exercised by tests and
synthetic/live scenes; prefs files that cannot be loaded are reported and never overwritten.
Headless/live cases run with `--no-prism-install` so missing-root cases assert the root is not
created and the install action stays hidden.

### Modpack icons, fullscreen defaults, unstarted detection and `.mrpack` export (post-M5)

- Real Prism icons: `decksplit-prism` loads `PrismLauncher/icons/<iconKey>.{webp,png,jpg,jpeg,svg}`
  with PNG/JPEG/WebP magic validation (WebP supported by Rune image loading) and falls back to the
  initial-letter tile when no safe icon is available.
- Fullscreen defaults: `decksplit4.configure_all_fullscreen(root)` delegates to
  `backend/fullscreen.py` and updates every safe instance directory (`fullscreen:true`, plus
  `exclusiveFullscreen:true` on modern Minecraft unless `DECKSPLIT_FULLSCREEN_MODE=borderless`).
  Existing options are preserved; missing/stub options are seeded from
  `minecraft/config/modpack_defaults/options.txt` or given a data `version:` discovered from a
  sibling/client jar, matching defaults are updated, and `startedCleanly:true` prevents Minecraft's
  interrupted-startup fullscreen reset. It runs on legacy `enable`/`launch`, bridge `prepare`,
  bridge `ensure-fullscreen`, and once after the app's first live catalog scan.
- Unstarted instances: catalog detection treats a positive `lastLaunchTime`/`lastTimePlayed`/
  `totalTimePlayed` in `instance.cfg` or a regular `.log` file under `minecraft/logs`/`.minecraft/logs`
  as started. Options/config files alone do not count. Unstarted base packs remain selectable but
  add a readiness blocker and disable Play with the reason shown beside readiness.
- `.mrpack` export: `backend/mrpack.py` (bridge command `export-mrpack --base-id ID [--output PATH]`)
  atomically writes a pack from a matching cached Prism original (`prism-cache`), or rebuilds from
  `mrpack/modrinth.index.json` + filtered game overrides (`rebuilt`), or generates a minimal index
  from `mmc-pack.json` + `mods/.index/*.pw.toml` (`generated`). Default output is
  `<root>/exports/<name>-<version>.mrpack`; symlinks and unsafe paths are rejected and instance
  files are never modified. The pack picker exposes `Export .mrpack` with progress/result/error UI;
  synthetic/fixture modes only log a simulation.
- Host checks: `cd backend && python3 -m unittest -q test_v4 test_serverpack test_bridge test_mrpack`
  (including `test_fullscreen`) and `python3 scripts/headless/run.py` (including `live_unstarted`,
  `live_export` and synthetic `catalog_export_preview`). Real Deck WebP icons, fullscreen options, unstarted launch flow and
  export file remain hardware validation items after deploy.

### Automatic Prism install verification (post-M5)

```bash
cargo test -p decksplit-prism --test install --locked          # 5 pass, 1 ignored
cargo test -p decksplit-prism --test install installs_latest_prism_from_github -- --ignored --exact
# manual live headless missing-root check (downloads/extracts latest Prism once, then rescans):
./target/debug/decksplit-app --root /tmp/decksplit-auto-root \
  --controllers-fixture fixtures/controllers/m3-live.json --runtime-display direct \
  --size 1280x800 --scale 1 --tree /tmp/decksplit-auto-tree.json --at mark:end --realtime \
  --script /tmp/decksplit-wait.json   # script: {"events":[{"t":8.0,"type":"mark","name":"end"}]}
ls /tmp/decksplit-auto-root/PrismLauncher/PrismLauncher
rm -rf /tmp/decksplit-auto-root /tmp/decksplit-auto-tree.json
```

Installer integration tests cover fresh install, merge/preserve/already-installed behavior,
ambiguous/unsafe layout, malicious archive paths/symlinks/special files and symlinked targets,
and a local HTTP server exercising progress, digest/size verification and staging cleanup. On
2026-12-21 the manual missing-root live run downloaded Prism 12.0.0 into
`/tmp/decksplit-auto-root/PrismLauncher/PrismLauncher`, rescanned to `MissingInstances`, and left no
staging directories. Add `--no-prism-install` to any deterministic/offline run; never point a live
run at repository fixtures.

## Maintained backend bridge (M5)

`backend/` is a maintained copy of legacy v0.4.3 (`decksplit.py`, `decksplit4.py`, helpers,
default Controlify profile, server generators and legacy tests) with provenance in
`backend/README.md`. Old `decksplit4.py launch`/manager remains available independently. The new
`backend/bridge.py` is explicit-player and cooperative with the native coordinator; see
`backend/BRIDGE-PROTOCOL.md` for commands (`list-packs`, `diagnose`, `prepare`, `launch-player`),
schema-1 events (`prepared`, `starting`, `child_started`, `exited`, `error`), exit codes and
security/privacy boundaries. `launch-player` takes the per-player `flock` and performs preparation
while holding it, launches Prism with legacy `--dir/--launch/--profile/--offline/--server`
arguments, and holds the lock until Prism and any matching live Java process exit. No PartyDeck
HOME/profile inference, no handler/`.pd2` requirement for the native flow, and no secrets/raw
device paths/launcher env in events or logs. Legacy `decksplit.py` stays above 500 lines as a
documented verbatim parity exception; new bridge code lives separately.

Backend tests:

```bash
cd backend
python3 -m unittest -v test_bridge               # 9 explicit-player bridge tests
python3 -m unittest -v test_v4 test_serverpack   # 27 legacy tests preserved
# combined: 38 tests OK
```

## Runtime extraction and harmless isolation (M4)

The runtime crate is independent of Rune and keeps PartyDeck `v0.8.7-f` attribution (see
`THIRD_PARTY_NOTICES.md` and `crates/decksplit-runtime/assets/PROVENANCE.md`). It contains:

- pure planner (`plan.rs`, `validate.rs`, `error.rs`) for Gamescope `-W/-H`, `--backend=sdl`,
  `--display-index`, KBM flags, Bubblewrap `--die-with-parent`, `--dev-bind / /`, `--tmpfs /tmp`,
  `--tmpfs /dev/input`, per-slot assigned evdev/js sibling binds, masked hidraw `/dev/null` binds
  and SDL environment, excluding Proton/UMU/Goldberg/Steam-runtime wrappers/overlays; panel
  geometry comes from `decksplit-core` layout/geometry;
- pre-spawn validation for missing dependencies (`bwrap`, `gamescope`, `kwin_wayland`/`qdbus6` as
  required), invalid executables, missing working directories and stale device host paths;
- KWin split-screen scripts copied verbatim with MIT provenance, embedded via `include_str!`, and
  DBus/Gaming Mode command planning (never executed on host tests);
- owned process-group supervision (`process.rs`, `supervisor.rs`): `process_group(0)` owned groups,
  SIGTERM then grace wait then SIGKILL only owned groups, reverse-order cleanup, bounded reaping,
  failure isolation per slot, sanitized logs/summaries (environment keys only, no paths/values);
- `decksplit-runtime-cli` (options/request/run split across `cli/`) and harmless
  `decksplit-slot-probe`.

Build and run the local smoke/evidence checks:

```bash
cargo build -p decksplit-runtime --locked
python3 scripts/runtime_smoke.py
```

Verified result: **PASS** for two direct-bwrap isolated probe slots, graceful cancellation, and
forced cleanup after grace timeout (stubborn descendant reaped). Evidence is generated under
(gitignored) `artifacts/m4/final/`: `runtime/manifest.json`, `runtime/slot-0-report.json`,
`runtime/slot-1-report.json`, `runtime-isolation.json`, `runtime-cancel/manifest.json`,
`runtime-forced/manifest.json`, plus per-slot/session logs. Earlier M4 evidence showed configured
panels `1280x400` at `(0,0)` and `(0,400)`, host display via `xdpyinfo` (`4920x1920`, `DISPLAY=:0`)
for the direct-bwrap probe (not nested Gamescope), slot 0 seeing only `/dev/input/event41` with
`button:South:pressed`, slot 1 only `event42` with `button:East:pressed`, unassigned nodes absent
and `/dev/input/hidraw9` masked/unreadable, cancellation `stopped_by_request=true`, and forced mode
`forced=true`/`timed_out=true` with stubborn descendant gone.

Direct CLI examples (explicit `--display direct` is a local host-test backend with no nested
displays; it is not the Gamescope production path):

```bash
./target/debug/decksplit-runtime-cli --display gamescope --dry-run   # fails early if gamescope absent
./target/debug/decksplit-runtime-cli --display direct --screen 1280x800 \
  --layout top-bottom --slots 2 \
  --device 0:gamepad:target/tmp/event-a.bin:/dev/input/event41 \
  --device 1:gamepad:target/tmp/event-b.bin:/dev/input/event42 \
  --mask-hidraw /dev/input/hidraw9 --duration-ms 80 --spawn-delay-ms 10 \
  --out artifacts/m4/final/runtime --wait-ms 5000
./target/debug/decksplit-runtime-cli --display direct --program /bin/true \
  --duration-ms 10 --out /tmp/decksplit-runtime-true
```

Notes/caveats on the verified host: `bwrap`, `xdpyinfo`, `kwin_wayland`, `qdbus6` and `steam` are
present, but `gamescope` is absent; `--display gamescope` exits 2 before spawn and leaves output
directory untouched. KWin DBus script loading and Gaming Mode focus/return were intentionally not
executed locally. Temporary paths inside Bubblewrap must live outside `/tmp` because the sandbox
mounts `--tmpfs /tmp`; smoke/tests use `target/tmp` or `CARGO_TARGET_TMPDIR`.

## M5 session coordinator and smoke (host evidence)

`decksplit-runtime`'s `session.rs` validates a `SessionRequest` (root, base ID, aliases, optional
server/account, device paths, layout, screen size) and builds a `RuntimePlan` with one bridge
command per slot. `parse_bridge_events` accepts only allowlisted schema-1 events (including
`bridge_version`) and drops unexpected fields. `decksplit-session-cli` drives that plan through
`SessionSupervisor`, writes sanitized manifests/logs and returns non-zero on slot failure,
cancellation failure or KWin stop error. `scripts/session_smoke.py` uses a temporary root, the
actual maintained bridge behind a host-Prism-guard wrapper, a fake Prism executable launching a
fake `java` process, and synthetic evdev files; evidence is written under gitignored
`artifacts/m5/final/`.

Run:

```bash
cargo build -p decksplit-runtime --locked
python3 scripts/session_smoke.py
```

Verified result: **PASS**:

- two explicit-alias direct-bwrap slots (`Kalle`, `Alina`) run the maintained bridge with
  `--server 192.168.1.50:25565` and existing profile `Owner`; events per slot are
  `prepared → starting → child_started → exited`; Controlify warning is propagated; slot 0 sees
  only `/dev/input/event41`, slot 1 only `event42`, unassigned `event43` absent; legacy
  `decksplit-v4.json` schema 4 has distinct player IDs; no `v4-handlers`/`PartyDeck` directories;
  `SECRET-TOKEN-MUST-NOT-APPEAR` is absent from slot logs and manifest;
- cancellation stops the owned slot cleanly with `cancelled=true`, `stopped_by_request=true`,
  signal 15 and no error. Evidence: `artifacts/m5/final/session-two-slots/manifest.json`,
  `logs/slot-{0,1}.log`, `session-two-slots.json`, `session-cancel/manifest.json`,
  `logs/slot-0.log`, `session-cancel.json`.

Direct CLI example pattern (use temp root/device files; `--dry-run` prints the sanitized plan and
performs no launch):

```bash
./target/debug/decksplit-session-cli --root /tmp/decksplit-m5-root --base-id foo \
  --player Kalle=target/tmp/event-a.bin:/dev/input/event41 \
  --display direct --dry-run
```

## Headless verification (Rune's tooling)

The scripts use Rune's real headless renderer/layout engine with pinned Rune tools. Commands
explicitly pass `--scale 1` so PNG pixel dimensions equal logical viewport sizes.

### Scene screenshots and trees (141 artifacts, 46 scenes)

```bash
cargo build -p decksplit-app --locked
python3 scripts/headless/scenes.py
```

This runs 46 scenes at `1280x800`, `1280x720` and `800x600`, plus `default`, `four-players` and
`left-right` at `1920x1080`, writing:

- `artifacts/m3/final/scenes/screenshots/<scene>-<size>.png`
- `artifacts/m3/final/scenes/trees/<scene>-<size>.json`
- `artifacts/m3/final/scenes/scenes-manifest.json`

Scene inventory: 28 fixture scenes (`default`, `left-right`, `four-players`, `three-players`,
`one-player`, `no-players`, `no-packs`, `ambiguous`, `disconnected`, `warning`, `long-names`,
`swapped`, `player-details`, `player-swap`, `swap-confirm`, `assignment`, `assignment-conflict`,
`join`, `connection`, `issues`, `open-prism`, `menu`, `running`, `launch-failure`, `pack-picker`,
`settings`, `logs`, `about`); 12 M2/post-M5 synthetic catalog scenes (`catalog-ready`,
`catalog-loading`, `catalog-missing-root`, `catalog-missing-prism`, `catalog-missing-instances`,
`catalog-installing`, `catalog-install-failed`, `catalog-stale`, `catalog-invalid`,
`catalog-prefs-error`, `catalog-pack-picker`, `catalog-open-prism`); 3 M3 controller scenes
(`controller-conflict`, `controller-port`, `controllers-virtual`); and 3 M5 synthetic live-session
previews (`live-preparing`, `live-running`, `live-failed`; no process/slot launch). The script
verifies PNG header dimensions, tree `viewport` and `scale == 1.0`. Verified result: **141/141 scene
artifacts rendered at scale 1**. `artifacts/` and `target/` are ignored by git; these are generated
evidence for review.

Equivalent single-scene command:

```bash
./target/debug/decksplit-app --scene live-running --size 1280x800 --scale 1 \
  --snap /tmp/decksplit-default.png --tree /tmp/decksplit-default.json
./target/debug/decksplit-app --list-scenes
```

### Scripted interaction checks (92 checks: 73 synthetic/fixture + 19 live)

```bash
python3 scripts/headless/run.py
```

`scripts/headless/run.py` drives each scenario JSON in `scripts/headless/*.json` through Rune's
`--script` virtual-clock input (taps, keys, typed text, marks) and asserts resulting PNG/tree state
at `--at mark:end` across requested sizes. Verified result: **92/92 scripted headless checks
passed**. Outputs go to `artifacts/m3/final/scripts/<case>-<size>.png`, `.json` and
`manifest.json`.

Coverage includes all M1.5/M2/M3 fixture and catalog interactions, 3 synthetic M5 live session
previews (`live_preparing`, `live_running`, `live_failed`), and 4 post-M5 synthetic Prism install
checks: `catalog_installing_progress` at 1280×800/800×600 (pack-strip progress phase, Play
disabled, install action hidden during install) and `catalog_install_failed_retry` at 1280×800/800×600
(failure reason in pack strip, `Retry install` action, synthetic retry logs simulation with no
network/file access, Play blocked). The 19 live `--root` cases run with `--realtime`, `--no-prism-install`,
temporary copies of `fixtures/prism-root` and temporary controller replay JSON (never repository
fixtures; digests are checked unchanged before/after the whole suite) with preseeded native prefs
containing only opaque hashed fingerprints and mode `0600`. They verify:

- initial live scan ready with 4 base packs, 2 generated/legacy clones hidden, 1 invalid skipped;
  lobby catalog status section and Refresh button absent; `catalog-indicator` header, footer
  controller hints, two remembered connected players and `decksplit-native.json` created at mode
  `0600` with no raw serials;
- picker lists exactly four base packs, hides generated/legacy/invalid instances, labels duplicate
  stable IDs and `Controlify: unknown`, shows live root without a Refresh button;
- switching saves outgoing per-pack layout/server, restores incoming prefs and persists global
  `last_base_id`; the filesystem watcher automatically discovers an externally added instance and
  reports 5 base packs without any Refresh tap;
- Open Prism success logs the harmless executable launch; missing executable shows an alert error
  modal and spawns nothing;
- invalid/future native prefs reported in readiness Details/Settings and original bytes untouched;
  bindings stay empty so Play is blocked by missing controller assignment, not the prefs error;
- missing root is not created (with `--no-prism-install`), blocks Play, names the root in Issues and
  hides the `Install Prism` action;
- Settings controllers card shows source, `2 connected · 2 remembered · 0 ignored virtual`, owners
  and Rescan (no Refresh catalog button);
- hotplug/reorder rewrites the temp replay to reversed event41/42, empty snapshot, then reversed
  again; logs record disconnect, re-match by opaque identity and reconnect, both players keeping
  remembered controllers across new event nodes;
- conflicting stored bindings for one fingerprint (different players) surface two conflict rows,
  three blockers, blocked Play and persist unchanged;
- port-fallback binding stays remembered with warning text, persists `kind=port` and opaque
  fingerprint without raw USB path and does not block Play;
- virtual duplicate is counted/logged as ignored, physical controller stays single, absent
  controller stays disconnected, no raw serial logged;
- ambiguous identical controllers without identity stay unassigned, warn, block Play and persist no
  bindings;
- live Assign waiting dialog shows non-pressable status rows, safe Back focus, waiting status and
  does not capture/persist on row taps;
- new M5 `live_play_failure`/`live_play_dismiss` use a temp controller fixture replacing the event10
  node path with a missing node and `--runtime-display direct`; Play shows the live failure screen
  naming `stale evdev path`, Return to lobby focus, no stop action/simulated running/lobby footer;
  Return to lobby logs dismissal, opens logs and preserves `Play could not start`/dismissal log
  lines;
- legacy `decksplit-v4.json` bytes and harmless executable stay untouched in every applicable
  case.

Equivalent single script command:

```bash
./target/debug/decksplit-app --scene default --script scripts/headless/pack_select.json \
  --size 1280x800 --scale 1 \
  --snap /tmp/out.png --tree /tmp/out.json --at mark:end
```

Live script pattern (use temp root and temp controller fixture copy):

```bash
cp -a fixtures/prism-root /tmp/decksplit-m5-root
cp fixtures/controllers/m3-live.json /tmp/decksplit-m5-controllers.json
./target/debug/decksplit-app --root /tmp/decksplit-m5-root \
  --controllers-fixture /tmp/decksplit-m5-controllers.json \
  --runtime-display direct \
  --script scripts/headless/m2_live_ready.json --realtime \
  --size 1280x800 --scale 1 --snap /tmp/live.png --tree /tmp/live.json --at mark:end
```

Script JSON format is Rune's documented headless input format (`{"events": [...]}` with
timestamped `tap`, `key`, `type`, `focus_key`, `mark` steps). See `ref/rune/crates/rune/README.md`
"Headless input scripts". The pinned headless tool supports pointer/keyboard/text events only;
live replay fixtures provide metadata, not input events, so controller navigation/capture edge
cases and live session success/cancel are covered by pure/app/runtime unit/integration tests and
`scripts/session_smoke.py`; real hardware controller input and real Minecraft/Prism launch remain
pending Steam Deck validation.

## Review checklist for M3/M4/M5/post-M5

- Confirm automatic Prism install boundaries: only live mode with missing portable executable and
  installer enabled; official GitHub releases only; stable non-draft/non-prerelease unique Linux
  x86-64 Qt6 portable `.tar.gz`; verified size/optional `sha256:` digest with progress; safe
  path/symlink/special-file archive validation; skip-existing merge preserves `instances/` and
  existing files; no overwrite of an existing install; failures retryable; fixture/synthetic reports
  no network/file I/O; headless/live tests pass `--no-prism-install`. No Prism binary is bundled.
- Confirm live Play behavior and limits: live mode validates explicit players/devices/server and
  invokes the maintained bridge per isolated slot; Controlify absence warns but launches; cancel
  stops owned groups; failure/return cleans up; fixture/synthetic Play stays simulation-only. No
  device grabs, permission changes, global key injection or `ref/` changes. App live success/cancel
  is host-verified via runtime/session tests and `scripts/session_smoke.py`; app live failure/dismiss
  via headless; real Minecraft/Prism hardware remains pending.
- Confirm bridge/backend boundaries: `backend/` is maintained copy with provenance and legacy tests
  intact; `bridge.py` takes explicit alias/base/server/optional existing account, acquires/holds
  per-player `flock` through Java exit, registers without handler/`.pd2`, emits allowlisted schema-1
  events and strips secrets/raw paths from logs. `decksplit.py` is the documented verbatim >500-line
  parity exception.
- Confirm root resolution/migration and ignored temp folders: `--root` > `DECKSPLIT_ROOT` >
  `<executable dir>/data`; legacy `<executable dir>/partydeck-minecraft` moves to `data` only when
  `data` is absent, without following symlinks or touching explicit overrides; hidden dot-prefixed
  instance directories like `.tmp` are skipped without `invalid skipped` count or issue (fixture
  invalid JSON still reported).
- Confirm controller/display/Controlify behavior: Start assigns only an unowned connected controller
  to the first available player and cannot hijack modals/capture/sessions; controller input is
  paused while unfocused; default missing-Gamescope fallback warns while explicit gamescope stays
  strict; Controlify status uses exact mod metadata IDs in enabled top-level JARs rather than
  filenames.
- Confirm read-only treatment of Prism/legacy during catalog scanning and controller discovery;
  only native `decksplit-native.json` schema 1 is written atomically (mode `0600`) and invalid/
  future files are never overwritten. The enabled live Prism installer may create/populate
  `<root>/PrismLauncher` when the portable executable is missing while preserving existing user
  files; Live Play may update legacy v4 state/player clones inside the managed root through the
  bridge for v4 compatibility; never point runs at repository fixtures.
- Confirm controller identity rules: serial/unique confidence 100, port fallback 60 with warning,
  ambiguous identity-less controllers never auto-bound/persisted, conflicts never shared, virtual/
  Steam Input duplicates ignored to prevent double slots.
- Inspect scene/script evidence under `artifacts/m3/final/` (especially `catalog-installing-*`,
  `catalog-install-failed-*`, `catalog_installing_progress-*`, `catalog_install_failed_retry-*`,
  `live-preparing`, `live-running`, `live-failed`, `live_play_failure-1280x800`,
  `live_play_dismiss-1280x800`, `live_settings_controllers`, `live_hotplug_reorder`,
  `live_conflict_preseed`, `live_port_fallback`, `live_virtual_*`, `live_ambiguous`,
  `live_assign_waiting`) and M4/M5 runtime evidence under `artifacts/m4/final/` and
  `artifacts/m5/final/`.
- Re-run Cargo checks, backend tests, `scripts/runtime_smoke.py`, `scripts/session_smoke.py`, and
  both Python headless scripts above. Confirm PartyDeck attribution/provenance and verbatim KWin
  scripts; KWin DBus/Gaming Mode commands are plan-only locally.
- Keep `ref/` untouched, preserve existing v4 installations, and use temporary copies for live
  runs; no sudo/system changes.

## Known environment caveats

- No physical Steam Deck hardware, real user Prism/accounts or physical controllers available.
  Host Xbox sysfs discovery and exact Controlify metadata detection on the local real
  `controlify-4.1.0-mc26.4-universal.jar` were verified; real Prism scanning, icon decoding,
  portable executable launch, SteamOS paths, legacy v4 coexistence, real
  Minecraft/fullscreen/account chooser behavior and real two-client gameplay remain pending hardware
  validation. Real controller enumeration/hotplug, physical capture/navigation, Start quick-connect
  and focus gating with physical input, audio isolation, Gamescope/KWin/Gaming Mode and Prism bridge
  Java-lock behavior remain unverified on hardware. Latest Prism download/extraction was
  host-verified against live GitHub on 2026-12-21, but Prism first-run instance creation/account
  chooser/Minecraft launch after auto-install is not yet hardware-validated; upstream API/asset
  layout changes surface as a retryable install failure, and size/digest verification relies on
  release metadata when supplied.
- `gamescope` is not installed on verification host; default Play now host-tests via the automatic
  direct-Bubblewrap fallback, while real nested-display panel validation and Desktop/Gaming Mode
  launch remain pending. KWin DBus script integration and focus/return are plan/contract-tested
  only and were deliberately not executed. Host has an unrelated desktop `prismlauncher`; session
  tests/smoke use a wrapper patching only that guard on temp fixtures, and no real Minecraft/Java
  launch occurred. App live success/cancel is not headless-scripted against a deterministic
  synthetic event node; failure/dismiss is headless-tested. Physical controller input is covered by
  unit tests rather than headless scripts because replay fixtures carry metadata only.
- `decksplit.py` remains above 500 lines as a documented verbatim legacy exception; new M5 code is
  split across `bridge.py`, runtime `session{,_cli}.rs`, and app session modules. `scenes.rs` was
  restored to its pre-M5 575-line size by moving live synthetic scenes to `scenes_live.rs`. Post-M5
  installer modules stay under 500 lines: app `catalog_install.rs` 438, prism `release.rs` 411,
  `archive.rs` 317, `install.rs` 281, `tests/install.rs` 414, platform `sha256.rs` 182.
- Upstream Rune workspace hello smoke is blocked by `psychoscript` dependency auth mismatch (see
  `docs/REFERENCE-FINDINGS.md`); this does not affect building the pinned Rune dependency here.
  Keep blocker visible; do not change global git config.
- Release builds omit Rune's headless tooling flags; use debug binary for scene/script evidence.
