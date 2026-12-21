# DeckSplit native — M4 runtime extraction and harmless isolation

Original native Rust/Rune lobby for split-screen Minecraft on Steam Deck. **M4 extracts the
PartyDeck runtime contract into a Rune-independent `decksplit-runtime` crate with owned process
supervision, a CLI adapter and a harmless slot probe.** The app still launches no
Minecraft/Java/Gamescope process, grabs no devices, changes no permissions and injects no global
keys; it never modifies Prism or legacy v4 state. The runtime CLI only launches harmless test
programs (`decksplit-slot-probe` or an explicit `--program`), and host tests use explicit
`--display direct` Bubblewrap mode without nested displays. Real Gamescope/KWin/hardware validation
and game launch remain pending (M4 hardware scope/M5).

## What exists

- `crates/decksplit-core` — pure reducer, fixture/catalog model, controller assignment/conflict
  rules, alias/server validation, layout geometry, pure controller navigation state machine
  (deadzone/repeat/edge detection), matching confidence/attention helpers and geometry tests.
  No Rune/OS/process/global state.
- `crates/decksplit-platform` — read-only Linux controller discovery and input: bounded path-safe
  sysfs scanning, physical-parent grouping (gamepad primary plus keyboard/mouse/hidraw/js
  siblings), virtual/Steam Input duplicate classification, SHA-256 opaque fingerprints (domain
  `decksplit-controller-v1`: serial/MAC-like unique at confidence 100, USB port + model fallback at
  60, no reliable identity -> weak model hint never auto-bound), labeled replay fixtures and
  read-only nonblocking evdev decoding. No grabs, permission changes or global key injection.
- `crates/decksplit-prism` — pure Rust read-only Prism catalog + native preferences: root
  resolution (`--root` > `DECKSPLIT_ROOT` > `~/partydeck-minecraft`), portable Prism executable
  detection, `instance.cfg`/`mmc-pack.json` parsing, safe icon checks, generated/legacy clone
  exclusion, duplicate-name disambiguation, deterministic sorting and locked/fsynced/atomic
  `decksplit-native.json` schema 1 persistence. M3 remembers players and opaque controller
  bindings with friendly disconnected labels; invalid/future/unsupported prefs files are reported
  and never overwritten. Duplicate bindings for different players are kept so core surfaces a
  conflict rather than silently sharing input.
- `crates/decksplit-app` — native Rune UI: live catalog worker with generation tokens, controller
  discovery/replay worker and reconciliation, Settings controllers card with Rescan and ignored
  virtual count, footer controller hints, pack picker (base packs only, stable IDs, unknown
  Controlify label), 2–4 player rows with remembered/disconnected/unassigned/ambiguous/conflict
  states, deliberate button-press capture modal (held/repeat/release ignored in live mode;
  fixture rows remain clickable stand-ins), app-level controller navigation mapped to Rune focus
  and semantic activation, layout picker/preview, optional server field, per-pack layout/server
  and global last pack, preflight warnings vs blockers, missing/stale/invalid/prefs-error catalog
  states, Open Prism (detected portable executable only), logs/settings/about catalog/controller
  details, and clearly labeled fixture Play simulation (running/stop/failure/retry). Default mode
  remains the self-contained fixture lobby; `--root`/`DECKSPLIT_ROOT` enables live read-only
  catalog and live controller runtime (or replay via `--controllers-fixture`).
- `crates/decksplit-runtime` — Rune-independent runtime extracted from PartyDeck `v0.8.7-f` with
  attribution: pure Gamescope/Bubblewrap command and environment planner (`-W/-H`, `--backend=sdl`,
  `--display-index`, KBM flags, `--die-with-parent`, `--dev-bind / /`, `--tmpfs /tmp`,
  `--tmpfs /dev/input`, assigned evdev/js sibling binds, masked hidraw `/dev/null` binds, SDL env,
  excluding Proton/UMU/Goldberg/Steam runtime overlays), dependency/executable/cwd/stale-device
  validation before spawn, KWin split-screen script assets copied verbatim with MIT provenance and
  DBus/Gaming Mode command planning (never executed by tests), owned process-group supervision
  (SIGTERM, grace wait, SIGKILL only owned groups, reverse cleanup, bounded reaping, sanitized logs),
  `decksplit-runtime-cli` and harmless `decksplit-slot-probe` reporting configured panel, actual
  display when detectible via `xdpyinfo`, visible `/dev/input`/hidraw nodes and decoded synthetic
  button evidence. No Minecraft/Java launch and no device grabs or permission changes.
- `fixtures/lobby.json` — synthetic packs/players/controllers (embedded in the binary; no runtime
  `ref/` dependency).
- `fixtures/prism-root/` — synthetic Prism root for tests/local demos (duplicate names, icons,
  renamed base, generated/legacy clones, malformed instance, harmless executable stand-in). Copy it
  to a temporary directory before running live mode so repository fixtures stay untouched.
- `fixtures/controllers/` — labeled replay JSON for live/hotplug/reorder/conflict/port-fallback/
  Bluetooth/virtual-duplicate coverage (metadata only; no device access). Copy before rewriting for
  hotplug demos/tests.
- `scripts/headless/` — reproducible Rune headless scene renderer, 83 scripted interaction checks
  (including 17 live `--root` cases) and 41 scenes.
- `scripts/runtime_smoke.py` — reproducible local M4 direct-bwrap smoke checks writing evidence to
  gitignored `artifacts/m4/final/`: two isolated probe slots with assigned/masked synthetic evdev
  and hidraw nodes, configured panel rectangles, graceful cancellation and forced cleanup of a
  stubborn descendant after grace timeout.
- `docs/` — supplied design/handoff docs plus `REFERENCE-FINDINGS.md`, `BUILD.md`, `PROGRESS.md`.
- `ref/` — read-only reference checkouts/snapshots (ignored by git, never modified at runtime).

## Quick start

```bash
cargo build -p decksplit-app --locked
cargo build -p decksplit-runtime --locked      # runtime CLI + harmless slot probe
./target/debug/decksplit-app                  # interactive fixture lobby (no device/file access)
./target/debug/decksplit-app --root /tmp/decksplit-m3-root \
  --controllers-fixture fixtures/controllers/m3-live.json  # live read-only catalog + replay
DECKSPLIT_ROOT=/tmp/decksplit-m3-root ./target/debug/decksplit-app  # live catalog + host sysfs/evdev
cargo test --workspace --locked               # 93 tests
python3 scripts/headless/run.py               # 83 scripted headless checks
python3 scripts/headless/scenes.py            # 126 scene PNG/tree artifacts (41 scenes)
python3 scripts/runtime_smoke.py              # M4 direct-bwrap isolation/cancellation/forced cleanup
```

Live-mode example without touching repository fixtures:

```bash
cp -a fixtures/prism-root /tmp/decksplit-m3-root
DECKSPLIT_ROOT=/tmp/decksplit-m3-root ./target/debug/decksplit-app \
  --controllers-fixture fixtures/controllers/m3-live.json
```

Without `--controllers-fixture` (or `DECKSPLIT_CONTROLLERS_FIXTURE`), live mode reads host Linux
sysfs and read-only nonblocking evdev nodes; it never grabs devices or changes permissions.

M4 runtime dry run / harmless local two-slot test (no Minecraft/Java/gamescope):

```bash
./target/debug/decksplit-runtime-cli --display gamescope --dry-run   # plan only; fails early if gamescope absent
./target/debug/decksplit-runtime-cli --display direct \
  --screen 1280x800 --layout top-bottom --slots 2 \
  --duration-ms 80 --out artifacts/m4/final/runtime
# or run the complete reproducible smoke/evidence script:
python3 scripts/runtime_smoke.py
```

`--display direct` is an explicit local host-test backend using Bubblewrap without nested displays;
configured panel dimensions are metadata passed to the probe. Gamescope/KWin DBus/Gaming Mode
integration is planned and validated by contract tests only, not executed on this host. See
`docs/BUILD.md` for exact commands, environment requirements, headless flags/artifacts and review
checklist; `docs/PROGRESS.md` for milestone status; `docs/REFERENCE-FINDINGS.md` for the pinned
Rune/PartyDeck/v0.4.3 audit and hardware gaps. Generated `artifacts/` and `target/` stay out of git
(`--scale 1` artifacts are exact logical pixels at 1280×800, 1280×720 and 800×600).

## Controls and scope

- Keyboard: Tab/Shift+Tab move focus, Enter/Space activate, arrows move within controls, Escape
  closes modals or stops the simulated session. Mouse is supported. Visible focus rings and
  compact 800×600 focus auto-scroll are included.
- Controller (live mode, when connected): D-pad/left stick move focus, A/confirm, B/back,
  X/refresh in main/picker context. Navigation is dispatched as app-level Rune focus/semantic
  actions, not OS key injection. Live Assign waits for a deliberate new button press; held/repeat/
  release and taps on status rows cannot capture or confirm.
- Prism is scanned read-only. `decksplit-native.json` is the only file written by live mode (in the
  managed root, not existing in the fixture root by default); legacy `decksplit-v4.json` is read
  only for generated-ID exclusion and never modified. `Open Prism` launches only a detected portable
  Prism executable or shows an error modal.
- Controller evidence is stored only as opaque local SHA-256 fingerprints and friendly labels; raw
  serials, Bluetooth MACs and device paths are never persisted or logged. Virtual/Steam Input
  duplicates are ignored to prevent double slots; identity-less controllers always require
  deliberate capture and are session-only/never auto-bound.
- Every app Play path is simulation-only and labeled as such. No Minecraft/Java/Gamescope/Prism
  process is spawned for app Play and no device grabs, permission changes or v4 installation files
  are touched. The M4 runtime crate/CLI launches only harmless test programs inside Bubblewrap;
  Minecraft/Java launch waits for M5.
- Known limitations: no physical Steam Deck/real controller or real Prism data validation yet;
  real hardware discovery/hotplug/capture/navigation remains pending; Controlify is unknown for real
  packs (nonblocking warning only); release builds lack Rune headless tooling flags (use debug for
  headless evidence); upstream `ref/rune` workspace `hello` smoke remains environment-blocked;
  `gamescope` is absent on the verification host so Desktop/Gaming Mode nested-display panels, KWin
  DBus script loading and focus/return flow are exercised only as plan/contract tests locally.
- Hardware validation (Steam Deck Desktop/Gaming Mode, built-in + external controllers, real Prism
  root/instances, Gamescope/KWin, Prism bridge/accounts/Minecraft) is pending and listed in
  `docs/PROGRESS.md`.

## License

DeckSplit source is MIT (`LICENSE`). Preserved reference notices and provenance are in
`THIRD_PARTY_NOTICES.md` and `docs/REFERENCE-FINDINGS.md`.
