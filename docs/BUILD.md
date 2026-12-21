# Building and testing DeckSplit (M0/M1/M1.5/M2/M3/M4)

## Scope and environment

DeckSplit is a Rust workspace targeting x86-64 Linux (SteamOS/Steam Deck in later hardware
testing). M4 adds a Rune-independent `decksplit-runtime` crate extracting PartyDeck's
Gamescope/Bubblewrap launch contract, owned process supervision, KWin/Gaming Mode command planning,
a CLI adapter and a harmless slot probe on top of the M3 read-only controller discovery/navigation
and M2 read-only Prism catalog/native preferences. The Rune app still launches no
Minecraft/Java/Gamescope process, grabs no devices, changes no device permissions and injects no
global key events; it never modifies Prism or legacy v4 state. The runtime CLI only launches
harmless test programs (`decksplit-slot-probe` or an explicit `--program`) and local verification
uses explicit `--display direct` Bubblewrap without nested displays. It has no runtime dependency
on `ref/`, does not install system/global configuration and writes only `decksplit-native.json` in
the selected managed root on live preference saves (fixture mode performs no I/O at all and opens
no devices). Runtime CLI output/evidence goes only to the explicitly requested `--out` directory.

- Toolchain: `rust-toolchain.toml` pins Rust `1.99.1` with `clippy` and `rustfmt`. The verified
  host used `rustc 1.99.1` / `cargo 1.99.1` on CachyOS Linux `7.3.9-2-cachyos` x86_64.
- Rune pin: `Cargo.toml` pins `rune` to
  `https://github.com/anomalyco/rune` rev `711cf8162f4dd167c7c3a6d05b51ddc24c245e5d`; all Rune
  crates resolve through that single git URL/rev. `Cargo.lock` is committed.
- Prism/PartyDeck references: M0 audit read the local checkouts in `ref/` only. Do not edit them.
- Dependencies: workspace uses cached `serde`/`serde_json` and `libc 0.2` (`decksplit-platform`
  read-only nonblocking evdev fcntl; `decksplit-runtime` also uses `libc` for owned process-group
  signalling). No heavy dependency or framework switch was added.
- M4 host tools: local direct-bwrap checks require `bwrap` (Bubblewrap); the probe optionally uses
  `xdpyinfo` to report the actual display dimensions when available. `gamescope` is required only
  for `--display gamescope` (absent on the verified host, where `--display gamescope` fails before
  spawn with exit code 2). KWin assets are embedded and its DBus/Gaming Mode commands are planned
  but never executed by tests; `kwin_wayland`/`qdbus6` need not be present for the checks.
- Native Linux window/GPU requirements: Rune's README lists runtime libraries `libxkbcommon`,
  `libwayland-client` (and Mesa/Vulkan drivers for GPU rendering). Headless `--snap`/`--tree`
  runs require no display server; this host rendered through Vulkan RADV. Do not install system
  packages with sudo as part of these instructions; use a workstation that already has the
  required runtime libraries or document a missing dependency instead.
- Network is needed on a fresh machine to fetch the pinned Rune git revision and crates; a warmed
  Cargo cache or offline vendoring can be used later. No framework substitution is intended.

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
`psychoscript` git dependency/global SSH URL rewrite; see `docs/REFERENCE-FINDINGS.md` for the
exact command and error. Do not patch `ref/rune` or global git config to work around it.

## Workspace checks

Run from the repository root:

```bash
cargo fmt --all -- --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build -p decksplit-app --locked
cargo build -p decksplit-runtime --locked
cargo build --release --locked
```

Expected/verified M4 results:

- `cargo fmt --all -- --check`: clean.
- `cargo test --workspace --locked`: **93 passed** — 7 app unit tests (catalog generation,
  controller replay/hotplug/reorder/reconnect, virtual/ambiguous filtering, port fallback/conflict,
  live prefs round-trip, held/repeat capture suppression, nav back/refresh precedence); 17
  `decksplit-core` unit tests; 20 core `tests/state.rs` integration tests; 5 core
  `tests/matching.rs` tests; 6 `decksplit-platform` unit tests plus 5 fixture replay tests; 16
  `decksplit-prism` tests (7 catalog, 6 preferences, 3 root); **17 `decksplit-runtime` tests** —
  3 `process` unit tests (graceful owned group reap, unrelated-process safety, forced stubborn
  descendant kill), 7 `tests/plan_contract.rs` contract tests (PartyDeck Gamescope/Bubblewrap
  command/env/device args, geometry/KBM flags, direct-bwrap/pad filter, validation errors,
  sanitized summary, AppImage bwrap selection, KWin/Gaming Mode plans without execution), 2
  `tests/isolation.rs` tests (two direct-bwrap probe slots isolate devices/panels; CLI two-slot
  run/cancellation), and 5 `tests/supervision.rs` tests (failed slot isolation/reporting, timeout
  SIGTERM/reap, forced stubborn-descendant kill, unrelated process safety, pre-spawn missing
  bwrap/stale device failure).
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: clean, no issues.
- `cargo build -p decksplit-app --locked`: produces `target/debug/decksplit-app`.
- `cargo build -p decksplit-runtime --locked`: produces `target/debug/decksplit-runtime-cli` and
  `target/debug/decksplit-slot-probe`.
- `cargo build --release --locked`: verified release build. Note: Rune's headless CLI flags
  (`--snap`, `--tree`, `--script`, `--list-scenes`) are always present in debug builds, but release
  builds require Rune's `tooling` feature. The current release binary is the normal GUI build; use
  the debug binary for the headless checks/artifacts.

To run the app interactively on a desktop session:

```bash
./target/debug/decksplit-app
# or
./target/release/decksplit-app
```

The app opens a native Rune window (`DeckSplit — M3 controllers and Prism catalog`) at 1280×800
logical pixels with a minimum size of 720×540. Default mode preserves the 41 deterministic
fixture/catalog/controller scenes with no I/O. Use Tab/Shift+Tab/arrow keys, Enter/Space and Escape;
mouse works too. Live controller navigation uses D-pad/left stick move, A confirm, B back, X
refresh through app-level Rune focus/semantic actions; it does not inject OS key events or grab
devices.

### Live read-only catalog and controller mode (M3)

`--root PATH` overrides `DECKSPLIT_ROOT`, which overrides the default managed root
`~/partydeck-minecraft`. Managed paths are `<root>/PrismLauncher` (portable executable
`PrismLauncher`/`prismlauncher`), `<root>/PrismLauncher/instances` and native preferences
`<root>/decksplit-native.json`. Live mode scans in a background worker with generation/root tokens,
shows base packs only (excluding `decksplit-` generated IDs and legacy `decksplit-v4.json` registered
player IDs), accepts per-pack layout/server and global last-pack edits, and `Open Prism` launches
only a detected portable executable.

Controller source selection in live mode: `--controllers-fixture PATH`,
`--controllers-fixture=PATH` or `DECKSPLIT_CONTROLLERS_FIXTURE=PATH` replays a labeled JSON fixture
(reloaded by the background worker for hotplug simulation). Without one, live mode reads host Linux
sysfs metadata and opens physical controller evdev nodes read-only/nonblocking. Replay and host
modes ignore virtual/Steam Input duplicates for slot matching, persist only opaque SHA-256
fingerprints and friendly labels, and never grab devices or change permissions.

Use a temporary copy of the synthetic fixture root (and any controller fixture you rewrite for
hotplug) for any live run that may save preferences or exercise Open Prism; never point live runs at
the repository fixtures directly:

```bash
cargo build -p decksplit-app --locked
cp -a fixtures/prism-root /tmp/decksplit-m3-root
DECKSPLIT_ROOT=/tmp/decksplit-m3-root ./target/debug/decksplit-app \
  --controllers-fixture fixtures/controllers/m3-live.json
# or
./target/debug/decksplit-app --root /tmp/decksplit-m3-root \
  --controllers-fixture fixtures/controllers/m3-live.json
```

The synthetic Prism root contains duplicate display names (`fabulously-optimized-main` /
`fabulously-optimized-copy`), a NeoForge pack (`tekkit-main`), a renamed base (`renamed-base`), a
generated clone (`decksplit-generated-1`), a legacy-registered clone (`legacy-player-pack`), an
invalid `mmc-pack.json` (`invalid-json`) and a harmless executable stand-in
(`PrismLauncher/PrismLauncher`, `exit 0`). See `fixtures/prism-root/README.md`. The controller
fixtures under `fixtures/controllers/` cover serial/Bluetooth identities, identical models with and
without serials, event-node reorder/reconnect, virtual duplicate, and USB port fallback; they are
metadata-only replay data and never open devices. Missing root, missing Prism executable, missing
instances, stale last pack, invalid instance, invalid/future/unsupported native prefs, conflicts,
port fallback, ambiguity and virtual duplicates are exercised by tests and synthetic/live scenes;
prefs files that cannot be loaded are reported and never overwritten, and scanning/saving never
creates a missing root.

## Headless verification (Rune's tooling)

The scripts use Rune's real headless renderer/layout engine with the pinned Rune tools. Their
commands explicitly pass `--scale 1` so PNG pixel dimensions equal logical viewport sizes.

### Scene screenshots and trees (126 artifacts, 41 scenes)

```bash
cargo build -p decksplit-app --locked
python3 scripts/headless/scenes.py
```

This runs 41 scenes at `1280x800`, `1280x720` and `800x600`, plus `default`, `four-players` and
`left-right` at `1920x1080`, writing:

- `artifacts/m3/final/scenes/screenshots/<scene>-<size>.png`
- `artifacts/m3/final/scenes/trees/<scene>-<size>.json`
- `artifacts/m3/final/scenes/scenes-manifest.json`

The 28 fixture scenes are `default`, `left-right`, `four-players`, `three-players`, `one-player`,
`no-players`, `no-packs`, `ambiguous`, `disconnected`, `warning`, `long-names`, `swapped`,
`player-details`, `player-swap`, `swap-confirm`, `assignment`, `assignment-conflict`, `join`,
`connection`, `issues`, `open-prism`, `menu`, `running`, `launch-failure`, `pack-picker`,
`settings`, `logs`, `about`. The 10 M2 synthetic catalog scenes preview catalog states without I/O:
`catalog-ready`, `catalog-loading`, `catalog-missing-root`, `catalog-missing-prism`,
`catalog-missing-instances`, `catalog-stale`, `catalog-invalid`, `catalog-prefs-error`,
`catalog-pack-picker`, `catalog-open-prism`. The 3 M3 controller scenes preview controller states
without device I/O: `controller-conflict`, `controller-port`, `controllers-virtual`.

The script verifies PNG header dimensions, tree `viewport` and `scale == 1.0`. Verified result:
**126/126 scene artifacts rendered at scale 1**. `artifacts/` and `target/` are intentionally
ignored by git; these are generated evidence for review.

Equivalent single-scene command pattern:

```bash
./target/debug/decksplit-app --scene catalog-ready --size 1280x800 --scale 1 \
  --snap /tmp/decksplit-default.png --tree /tmp/decksplit-default.json
./target/debug/decksplit-app --list-scenes
```

### Scripted interaction checks (83 checks: 66 synthetic/fixture + 17 live)

```bash
python3 scripts/headless/run.py
```

`scripts/headless/run.py` drives each scenario JSON in `scripts/headless/*.json` through Rune's
`--script` virtual-clock input (taps, keys, typed text, marks) and asserts the resulting PNG/tree
state at `--at mark:end` across the requested sizes. Verified result: **83/83 scripted headless
checks passed**. Outputs go to `artifacts/m3/final/scripts/<case>-<size>.png`, `.json` and
`manifest.json`.

Coverage includes all M1.5/M2 fixture and catalog interactions plus the M3 synthetic controller
scenes (conflict failure/blocked Play, port-fallback warning, virtual duplicate ignored in Settings).
The 17 live `--root` cases run with `--realtime` against temporary copies of `fixtures/prism-root`
and temporary controller replay JSON (never the repository fixtures; digests are checked unchanged
before/after the whole suite) with preseeded native prefs containing only opaque hashed fingerprints
and mode `0600`. They verify:

- initial live scan ready with 4 base packs, 2 generated/legacy clones hidden, 1 invalid skipped;
  `catalog-indicator` header, footer controller hints, two remembered connected players and
  `decksplit-native.json` created at mode `0600` with no raw serials;
- picker lists exactly the four base packs, hides generated/legacy/invalid instances, labels
  duplicate stable IDs and `Controlify: unknown`, shows the live root and Refresh;
- switching saves outgoing per-pack layout/server, restores incoming prefs and persists global
  `last_base_id`;
- in-session Refresh after externally adding an instance discovers 5 base packs;
- Open Prism success logs the harmless executable launch; missing executable shows an alert error
  modal and spawns nothing;
- invalid/future native prefs are reported in the status row and original bytes are untouched;
  bindings stay empty so Play is blocked by missing controller assignment, not by the prefs error;
- missing root is not created, blocks Play and names the root in Issues;
- Settings controllers card shows source, `2 connected · 2 remembered · 0 ignored virtual`, owners
  and Rescan/Refresh actions;
- hotplug/reorder rewrites the temp replay to reversed event41/42, an empty snapshot, then reversed
  again; logs record disconnect, re-match by opaque identity and reconnect, and both players keep
  their remembered controllers across new event nodes;
- conflicting stored bindings for one fingerprint (different players) surface two conflict rows,
  three blockers, blocked Play and persist unchanged rather than being silently shared;
- port-fallback binding stays remembered with warning text, persists `kind=port` and opaque
  fingerprint without raw USB path, and does not block Play;
- virtual duplicate is counted/logged as ignored, physical controller stays single, absent
  controller stays disconnected, and no raw serial is logged;
- ambiguous identical controllers without identity stay unassigned, warn, block Play and persist no
  bindings;
- live Assign waiting dialog shows non-pressable status rows, safe Back focus, waiting status and
  does not capture/persist on row taps;
- legacy `decksplit-v4.json` bytes and the harmless executable stay untouched in every applicable
  case.

Equivalent single script command pattern:

```bash
./target/debug/decksplit-app --scene default --script scripts/headless/pack_select.json \
  --size 1280x800 --scale 1 \
  --snap /tmp/out.png --tree /tmp/out.json --at mark:end
```

Live script pattern (use a temp root and temp controller fixture copy):

```bash
cp -a fixtures/prism-root /tmp/decksplit-m3-root
cp fixtures/controllers/m3-live.json /tmp/decksplit-m3-controllers.json
./target/debug/decksplit-app --root /tmp/decksplit-m3-root \
  --controllers-fixture /tmp/decksplit-m3-controllers.json \
  --script scripts/headless/m2_live_ready.json --realtime \
  --size 1280x800 --scale 1 --snap /tmp/live.png --tree /tmp/live.json --at mark:end
```

Script JSON format is Rune's documented headless input format (`{"events": [...]}` with timestamped
`tap`, `key`, `type`, `focus_key`, `mark` steps). See `ref/rune/crates/rune/README.md` "Headless
input scripts". The pinned headless tool supports pointer/keyboard/text events only; live replay
fixtures provide device metadata, not input events, so controller navigation/capture edge cases are
covered by pure/app unit tests and real hardware controller input remains pending Steam Deck
validation.

### Runtime extraction and harmless isolation (M4)

The runtime crate is independent of Rune and keeps PartyDeck `v0.8.7-f` attribution (see
`THIRD_PARTY_NOTICES.md` and `crates/decksplit-runtime/assets/PROVENANCE.md`). It contains:

- pure planner (`plan.rs`, `validate.rs`, `error.rs`) for Gamescope `-W/-H`, `--backend=sdl`,
  `--display-index`, KBM flags, Bubblewrap `--die-with-parent`, `--dev-bind / /`, `--tmpfs /tmp`,
  `--tmpfs /dev/input`, per-slot assigned evdev/js sibling binds, masked hidraw `/dev/null` binds
  and SDL environment, excluding Proton/UMU/Goldberg/Steam-runtime wrappers and overlays; panel
  geometry comes from `decksplit-core` layout/geometry;
- pre-spawn validation for missing dependencies (`bwrap`, `gamescope`, `kwin_wayland`/`qdbus6` as
  required), invalid executables, missing working directories and stale device host paths;
- KWin split-screen scripts copied verbatim with MIT provenance, embedded via `include_str!`, and
  DBus/Gaming Mode command planning (never executed on the host during tests);
- owned process-group supervision (`process.rs`, `supervisor.rs`): `process_group(0)` owned groups,
  SIGTERM then grace wait then SIGKILL only owned groups, reverse-order cleanup, bounded reaping,
  failure isolation per slot, sanitized logs/summaries (environment keys only, no paths/values);
- `decksplit-runtime-cli` (options/request/run split across `cli/`) and `decksplit-slot-probe`.

Build and run the local smoke/evidence checks:

```bash
cargo build -p decksplit-runtime --locked
python3 scripts/runtime_smoke.py
```

Verified result: **PASS** for two direct-bwrap isolated probe slots, graceful cancellation, and
forced cleanup after grace timeout (stubborn descendant reaped). Evidence is generated under
(gitignored) `artifacts/m4/final/`: `runtime/manifest.json`, `runtime/slot-0-report.json`,
`runtime/slot-1-report.json`, `runtime-isolation.json`, `runtime-cancel/manifest.json`,
`runtime-forced/manifest.json`, plus per-slot/session logs. Local evidence showed:

- configured panels `1280x400` at `(0,0)` and `(0,400)` in a `1280x800` top-bottom layout;
- actual display reported via `xdpyinfo` (`4920x1920`, `DISPLAY=:0`) for the direct-bwrap probe
  (host display, not nested Gamescope);
- slot 0 sees only `/dev/input/event41` and decodes `button:South:pressed`; slot 1 sees only
  `/dev/input/event42` and decodes `button:East:pressed`; unassigned synthetic nodes are absent and
  `/dev/input/hidraw9` is masked and unreadable (`permission-denied`);
- cancellation stops both slots gracefully with `stopped_by_request=true`; forced mode marks both
  `forced=true`, `timed_out=true`, and the stubborn descendant process is gone.

Direct CLI examples (explicit `--display direct` is a local host-test backend with no nested
displays; it is not the Gamescope production path):

```bash
# plan only (fails early with "missing runtime dependency: gamescope" if gamescope is absent)
./target/debug/decksplit-runtime-cli --display gamescope --dry-run

# harmless two-slot direct-bwrap probe with synthetic devices under target/tmp
./target/debug/decksplit-runtime-cli --display direct --screen 1280x800 \
  --layout top-bottom --slots 2 \
  --device 0:gamepad:target/tmp/event-a.bin:/dev/input/event41 \
  --device 1:gamepad:target/tmp/event-b.bin:/dev/input/event42 \
  --mask-hidraw /dev/input/hidraw9 --duration-ms 80 --spawn-delay-ms 10 \
  --out artifacts/m4/final/runtime --wait-ms 5000

# explicit program receives only --program-arg values (no generated probe flags)
./target/debug/decksplit-runtime-cli --display direct --program /bin/true \
  --duration-ms 10 --out /tmp/decksplit-runtime-true
```

Notes/caveats on the verified host: `bwrap`, `xdpyinfo`, `kwin_wayland`, `qdbus6` and `steam` are
present, but `gamescope` is absent; `--display gamescope` exits 2 before spawn and leaves the output
directory untouched. KWin DBus script loading and Gaming Mode focus/return were intentionally not
executed locally. Temporary paths inside Bubblewrap must be outside `/tmp` because the sandbox mounts
`--tmpfs /tmp`; the smoke script and tests use `target/tmp` or `CARGO_TARGET_TMPDIR`.

## Review checklist for M3/M4

- Confirm no real game/controller side effects: Play is labeled fixture simulation only, `Open
  Prism` launches only a detected portable executable (or shows an error modal), evdev is read-only
  nonblocking with no grabs/permission changes/global key injection, and `docs/PROGRESS.md` lists
  pending hardware work.
- Confirm read-only treatment of Prism and legacy data: scanning never writes, legacy
  `decksplit-v4.json`/Prism files/fixture roots stay byte-identical, and only native
  `decksplit-native.json` schema 1 is written (atomic, mode `0600`), with invalid/future/unsupported
  files reported and never overwritten. Controller bindings persist only opaque fingerprints and
  friendly labels.
- Confirm controller identity rules: serial/unique confidence 100, port fallback 60 with warning,
  ambiguous identity-less controllers never auto-bound/persisted, conflicts never shared, virtual/
  Steam Input duplicates ignored to prevent double slots.
- Inspect scene evidence under `artifacts/m3/final/scenes/` and script trees/screenshots under
  `artifacts/m3/final/scripts/` (especially `controller-conflict-*`, `controller-port-*`,
  `controllers-virtual-*`, `live_ready-1280x800.*`, `live_settings_controllers-1280x800.*`,
  `live_hotplug_reorder-1280x800.*`, `live_conflict_preseed-1280x800.*`,
  `live_port_fallback-1280x800.*`, `live_virtual_*`, `live_ambiguous-1280x800.*`,
  `live_assign_waiting-1280x800.*`).
- Re-run the Cargo checks and both Python headless scripts above.
- M4: confirm the app's Play path is still simulation-only and nothing in Rune spawns Minecraft/Java;
  runtime CLI only spawns harmless probes or explicit test programs inside Bubblewrap; no device
  grabs, permission changes or global key injection. Confirm PartyDeck attribution/provenance and
  that the KWin scripts are verbatim copies; KWin DBus/Gaming Mode commands are plan-only locally.
- M4: inspect `artifacts/m4/final/runtime-isolation.json`, `runtime/`, `runtime-cancel/` and
  `runtime-forced/` (two slots see only their assigned synthetic event node, hidraw masked,
  configured panels `1280x400` top/bottom, visible actual display via `xdpyinfo`, graceful
  cancellation and forced stubborn-descendant cleanup). Confirm `docs/PROGRESS.md` lists
  Gamescope/KWin/hardware validation as pending rather than complete.
- Re-run the Cargo checks, `python3 scripts/runtime_smoke.py`, and both Python headless scripts above.
- Keep `ref/` untouched, preserve existing v4 installations, and use temporary copies for live
  runs; no sudo/system changes.

## Known environment caveats

- No physical Steam Deck hardware or real user Prism/controller was available. Real Prism scanning
  on the user's Deck, real icon decoding, portable executable launch, SteamOS paths and legacy v4
  coexistence remain pending hardware validation. Real controller enumeration/hotplug, physical
  capture/navigation and input isolation/leak checks, audio isolation, Gamescope/KWin/Gaming Mode,
  Prism accounts/fullscreen and Minecraft launch remain unverified. The Rune app Play path is still
  a fixture simulation; M4 runtime isolation is host-verified in direct-bwrap test mode only, and
  real Minecraft launch is M5.
- `gamescope` is not installed on the verification host, so real nested-display panel validation
  and Desktop/Gaming Mode launch are pending; KWin DBus script integration and focus/return flow
  are plan/contract-tested only and were deliberately not executed. No physical controllers were
  attached, so real device isolation/input-leak validation on Deck remains pending.
- The upstream Rune workspace hello smoke is blocked by the `psychoscript` dependency auth mismatch
  (see `docs/REFERENCE-FINDINGS.md`); this does not affect building the pinned Rune dependency in
  this workspace. Keep the blocker visible in future audits rather than changing global git config.
- Release builds omit Rune's headless tooling flags; use the debug binary for scene/script evidence.
