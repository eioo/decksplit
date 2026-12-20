# Building and testing DeckSplit (M0/M1/M1.5/M2)

## Scope and environment

DeckSplit is a Rust workspace targeting x86-64 Linux (SteamOS/Steam Deck in later hardware
testing). M2 adds a read-only Prism catalog and native preferences on the host but still launches
no Minecraft/Java/Gamescope/PartyDeck process, performs no input masking/controller discovery and
never modifies Prism or legacy v4 state. It has no runtime dependency on `ref/`, does not install
system/global configuration and writes only `decksplit-native.json` in the selected managed root
on live preference saves (fixture mode performs no I/O at all).

- Toolchain: `rust-toolchain.toml` pins Rust `1.99.1` with `clippy` and `rustfmt`. The verified
  host used `rustc 1.99.1` / `cargo 1.99.1` on CachyOS Linux `7.3.9-2-cachyos` x86_64.
- Rune pin: `Cargo.toml` pins `rune` to
  `https://github.com/anomalyco/rune` rev `711cf8162f4dd167c7c3a6d05b51ddc24c245e5d`; all Rune
  crates resolve through that single git URL/rev. `Cargo.lock` is committed.
- Prism/PartyDeck references: M0 audit read the local checkouts in `ref/` only. Do not edit them.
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
cargo build --release --locked
```

Expected/verified M2 results:

- `cargo test --workspace --locked`: **49 passed** — 1 app unit test (stale catalog generation
  token + missing last-pack fallback), 12 `decksplit-core` unit tests, 20 core integration tests in
  `crates/decksplit-core/tests/state.rs`, 7 `decksplit-prism` catalog tests, 6 preference tests and
  3 root tests (16 in `crates/decksplit-prism`).
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: clean, no issues.
- `cargo build -p decksplit-app --locked`: produces `target/debug/decksplit-app`.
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

The app opens a native Rune window (`DeckSplit — Fixture Lobby`) at 1280×800 logical pixels with a
minimum size of 720×540. Default mode preserves the 28 M1.5 fixture scenes with no I/O. Use Tab/
Shift+Tab/arrow keys, Enter/Space and Escape; mouse works too. Actual gamepad hardware input is not
implemented/verified until M3; fixture device capture is driven by explicit in-app actions.

### Live read-only catalog mode (M2)

`--root PATH` overrides `DECKSPLIT_ROOT`, which overrides the default managed root
`~/partydeck-minecraft`. Managed paths are `<root>/PrismLauncher` (portable executable
`PrismLauncher`/`prismlauncher`), `<root>/PrismLauncher/instances` and native preferences
`<root>/decksplit-native.json`. Live mode scans in a background worker with generation/root tokens,
shows base packs only (excluding `decksplit-` generated IDs and legacy `decksplit-v4.json` registered
player IDs), accepts per-pack layout/server and global last-pack edits, and `Open Prism` launches
only a detected portable executable.

Use a temporary copy of the synthetic fixture root for any live run that may save preferences or
exercise Open Prism; never point live runs at the repository fixture directly:

```bash
cargo build -p decksplit-app --locked
cp -a fixtures/prism-root /tmp/decksplit-m2-root
DECKSPLIT_ROOT=/tmp/decksplit-m2-root ./target/debug/decksplit-app
# or
./target/debug/decksplit-app --root /tmp/decksplit-m2-root
```

The synthetic root contains duplicate display names (`fabulously-optimized-main` /
`fabulously-optimized-copy`), a NeoForge pack (`tekkit-main`), a renamed base (`renamed-base`), a
generated clone (`decksplit-generated-1`), a legacy-registered clone (`legacy-player-pack`), an
invalid `mmc-pack.json` (`invalid-json`) and a harmless executable stand-in
(`PrismLauncher/PrismLauncher`, `exit 0`). See `fixtures/prism-root/README.md`. Missing root,
missing Prism executable, missing instances, stale last pack, invalid instance and
invalid/future/unsupported native prefs are exercised by tests and synthetic scenes; prefs files
that cannot be loaded are reported and never overwritten, and scanning/saving never creates a
missing root.

## Headless verification (Rune's tooling)

The scripts use Rune's real headless renderer/layout engine with the pinned Rune tools. Their
commands explicitly pass `--scale 1` so PNG pixel dimensions equal logical viewport sizes.

### Scene screenshots and trees (117 artifacts, 38 scenes)

```bash
cargo build -p decksplit-app --locked
python3 scripts/headless/scenes.py
```

This runs 38 scenes at `1280x800`, `1280x720` and `800x600`, plus `default`, `four-players` and
`left-right` at `1920x1080`, writing:

- `artifacts/m2/final/scenes/screenshots/<scene>-<size>.png`
- `artifacts/m2/final/scenes/trees/<scene>-<size>.json`
- `artifacts/m2/final/scenes/scenes-manifest.json`

The 28 existing fixture scenes are `default`, `left-right`, `four-players`, `three-players`,
`one-player`, `no-players`, `no-packs`, `ambiguous`, `disconnected`, `warning`, `long-names`,
`swapped`, `player-details`, `player-swap`, `swap-confirm`, `assignment`, `assignment-conflict`,
`join`, `connection`, `issues`, `open-prism`, `menu`, `running`, `launch-failure`, `pack-picker`,
`settings`, `logs`, `about`. The 10 M2 synthetic catalog scenes preview catalog states without I/O:
`catalog-ready`, `catalog-loading`, `catalog-missing-root`, `catalog-missing-prism`,
`catalog-missing-instances`, `catalog-stale`, `catalog-invalid`, `catalog-prefs-error`,
`catalog-pack-picker`, `catalog-open-prism`.

The script verifies PNG header dimensions, tree `viewport` and `scale == 1.0`. Verified result:
**117/117 scene artifacts rendered at scale 1**. `artifacts/` and `target/` are intentionally
ignored by git; these are generated evidence for review.

Equivalent single-scene command pattern:

```bash
./target/debug/decksplit-app --scene catalog-ready --size 1280x800 --scale 1 \
  --snap /tmp/decksplit-default.png --tree /tmp/decksplit-default.json
./target/debug/decksplit-app --list-scenes
```

### Scripted interaction checks (71 checks: 62 synthetic/fixture + 9 live)

```bash
python3 scripts/headless/run.py
```

`scripts/headless/run.py` drives each scenario JSON in `scripts/headless/*.json` through Rune's
`--script` virtual-clock input (taps, keys, typed text, marks) and asserts the resulting PNG/tree
state at `--at mark:end` across the requested sizes. Verified result: **71/71 scripted headless
checks passed**. Outputs go to `artifacts/m2/final/scripts/<case>-<size>.png`, `.json` and
`manifest.json`.

Coverage includes all M1.5 fixture interactions (pack selection, duplicate stable-ID
disambiguation, layout focus/selection and 800×600 focus auto-scroll, server draft
invalid/disabled Apply/cancel/valid apply/LAN apply, assignment cancel/confirm/conflict
confirm/conflict move, ambiguous capture + session-only assignment, swap confirm/cancel Escape
step-back, join add+assign + four-player cap, settings reset/reconnect, menu → logs, logs clear,
about, Open Prism simulation, Escape modal/region/subview focus restore, details from region/
keyboard focus/compact body scroll, unassign, directional arrows, modal focus trap, issues
diagnostics/advisory/blocker details, Play running/stop/failure/retry/Escape/dismiss, compact
800×600 sessions) plus 13 synthetic catalog UI/readiness/settings cases and 9 live `--root` cases.

Live cases run with `--realtime` against a temporary copy of `fixtures/prism-root` (never the
repository fixture) and verify:

- initial live scan ready with 4 base packs, 2 generated/legacy clones hidden, 1 invalid skipped;
  `catalog-indicator` header and catalog status row and `decksplit-native.json` created at mode `0600`;
- picker lists exactly the four base packs, hides generated/legacy/invalid instances, labels
  duplicate stable IDs and `Controlify: unknown`, shows the live root and Refresh;
- switching saves outgoing per-pack layout/server, restores incoming prefs and persists global
  `last_base_id`;
- in-session Refresh after externally adding an instance discovers 5 base packs;
- Open Prism success logs the harmless executable launch; missing executable shows an alert error
  modal and spawns nothing;
- invalid/future native prefs are reported in the status row and original bytes are untouched;
- missing root is not created, blocks Play and names the root in Issues;
- legacy `decksplit-v4.json` bytes and the harmless executable stay untouched, and the repository
  fixture root digest is checked unchanged before/after the whole suite.

Equivalent single script command pattern:

```bash
./target/debug/decksplit-app --scene default --script scripts/headless/pack_select.json \
  --size 1280x800 --scale 1 \
  --snap /tmp/out.png --tree /tmp/out.json --at mark:end
```

Live script pattern (use a temp root copy):

```bash
cp -a fixtures/prism-root /tmp/decksplit-m2-root
./target/debug/decksplit-app --root /tmp/decksplit-m2-root \
  --script scripts/headless/m2_live_ready.json --realtime \
  --size 1280x800 --scale 1 --snap /tmp/live.png --tree /tmp/live.json --at mark:end
```

Script JSON format is Rune's documented headless input format (`{"events": [...]}` with timestamped
`tap`, `key`, `type`, `focus_key`, `mark` steps). See `ref/rune/crates/rune/README.md` "Headless
input scripts". The pinned headless tool supports pointer/keyboard/text events only; gamepad
hardware navigation is not simulated by this script format and remains pending Steam Deck/M3 work.

## Review checklist for M2

- Confirm no real game/controller/runtime effects: Play is labeled fixture simulation only,
  `Open Prism` launches only a detected portable executable (or shows an error modal), and
  `docs/PROGRESS.md` lists pending hardware work.
- Confirm read-only treatment of Prism and legacy data: scanning never writes, legacy
  `decksplit-v4.json`/Prism files/fixture root stay byte-identical, and only native
  `decksplit-native.json` schema 1 is written (atomic, mode `0600`), with invalid/future/unsupported
  files reported and never overwritten.
- Inspect scene evidence under `artifacts/m2/final/scenes/` and script trees/screenshots under
  `artifacts/m2/final/scripts/` (especially `live_ready-1280x800.*`, `live_picker-*`,
  `live_prefs_switch-1280x800.*`, `live_refresh-1280x800.*`, `live_open_prism*`,
  `live_invalid_prefs-*`, `live_missing_root-*`, `catalog-*`).
- Re-run the Cargo checks and both Python headless scripts above.
- Keep `ref/` untouched, preserve existing v4 installations, and use temporary copies for live
  runs; no sudo/system changes.

## Known environment caveats

- No physical Steam Deck hardware or real user Prism root was available. Real Prism scanning on
  the user's Deck, real icon decoding, portable executable launch, SteamOS paths, and legacy v4
  coexistence remain pending hardware validation. Real controller enumeration/hotplug, input/audio
  isolation, Gamescope/KWin/Gaming Mode, Prism accounts/fullscreen and Minecraft launch remain
  unverified and are not implemented (Play is still a fixture simulation; live players/controllers
  remain fixture data until M3).
- The upstream Rune workspace hello smoke is blocked by the `psychoscript` dependency auth mismatch
  (see `docs/REFERENCE-FINDINGS.md`); this does not affect building the pinned Rune dependency in
  this workspace. Keep the blocker visible in future audits rather than changing global git config.
