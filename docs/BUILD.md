# Building and testing DeckSplit (M0/M1)

## Scope and environment

DeckSplit is a Rust workspace targeting x86-64 Linux (SteamOS/Steam Deck in later hardware
testing). M0/M1 contains only a native Rune fixture lobby; it has no runtime dependency on `ref/`,
does not modify a v4 installation, launches no Minecraft/Prism/PartyDeck process and performs no
global git/system configuration changes.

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

Expected/verified M1 results:

- `cargo test --workspace --locked`: 4 `decksplit-core` unit geometry tests + 19 integration tests
  in `crates/decksplit-core/tests/state.rs` = **23 passed**. The app crate has no unit tests;
  UI behavior is covered by the scripted headless suite below.
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: clean, no warnings.
- `cargo build -p decksplit-app --locked`: produces `target/debug/decksplit-app`.
- `cargo build --release --locked`: verified release build (69 crates compiled, ~1m12s). Note:
  Rune's headless CLI flags (`--snap`, `--tree`, `--script`, `--list-scenes`) are always present in
  debug builds, but release builds require Rune's `tooling` feature. The current release binary is
  the normal GUI build; use the debug binary for the headless checks/artifacts in M1.

To run the app interactively on a desktop session:

```bash
./target/debug/decksplit-app
# or
./target/release/decksplit-app
```

The app opens a native Rune window (`DeckSplit — Fixture Lobby`) at 1280×800 logical pixels with a
minimum size of 720×540. Use Tab/Shift+Tab/arrow keys, Enter/Space and Escape; mouse works too.

## Headless verification (Rune's tooling)

The scripts use Rune's real headless renderer/layout engine with the pinned Rune tools. Their
commands explicitly pass `--scale 1` so PNG pixel dimensions equal logical viewport sizes.

### Scene screenshots and trees (42 artifacts)

```bash
cargo build -p decksplit-app --locked
python3 scripts/headless/scenes.py
```

This runs the 14 scenes (`default`, `four-players`, `no-packs`, `ambiguous`, `disconnected`,
`warning`, `assignment`, `assignment-conflict`, `running`, `launch-failure`, `pack-picker`,
`settings`, `logs`, `about`) at `1280x800`, `1280x720` and `800x600`, writing:

- `artifacts/m1/screenshots/<scene>-<size>.png`
- `artifacts/m1/trees/<scene>-<size>.json`
- `artifacts/m1/scenes-manifest.json`

The script verifies PNG header dimensions, tree `viewport` and `scale == 1.0`. `artifacts/` and
`target/` are intentionally ignored by git; these are generated evidence for review.

Equivalent single-scene command pattern:

```bash
./target/debug/decksplit-app --scene default --size 1280x800 --scale 1 \
  --snap /tmp/decksplit-default.png --tree /tmp/decksplit-default.json
./target/debug/decksplit-app --list-scenes
```

### Scripted interaction checks (25 checks)

```bash
python3 scripts/headless/run.py
```

`scripts/headless/run.py` drives each scenario JSON in `scripts/headless/*.json` through Rune's
`--script` virtual-clock input (taps, keys, typed text, marks) and asserts the resulting PNG/tree
state at `--at mark:end` across the three sizes where listed. Verified result:
**25/25 scripted headless checks passed**. Outputs go to `artifacts/m1/scripts/<case>-<size>.png`,
`.json` and `manifest.json`. Coverage includes pack selection and duplicate stable-ID display,
layout change and 800×600 focus auto-scroll, invalid/valid server text, assignment cancel/confirm,
conflict error + deliberate move, ambiguous controller capture + session-only assignment, empty
catalog blocked Play, Play running/stop/failure/retry, Escape closing modals/session, Tab/Shift+Tab/
Enter focus, and settings reset.

Equivalent single script command pattern:

```bash
./target/debug/decksplit-app --scene default --script scripts/headless/pack_select.json \
  --size 1280x800 --scale 1 \
  --snap /tmp/out.png --tree /tmp/out.json --at mark:end
```

Script JSON format is Rune's documented headless input format (`{"events": [...]}` with timestamped
`tap`, `key`, `type`, `mark` steps). See `ref/rune/crates/rune/README.md` "Headless input scripts".

## Review checklist for M1

- Confirm no real launch/process/prism/controller effects: Play is labeled `FIXTURE SIMULATION` /
  `SIMULATION ONLY`, and `docs/PROGRESS.md` lists pending hardware work.
- Inspect representative PNGs at all three sizes and the element trees:
  `artifacts/m1/screenshots/*.png`, `artifacts/m1/trees/*.json`; script evidence under
  `artifacts/m1/scripts/`.
- Re-run the four Cargo checks and both Python headless scripts above.
- Keep `ref/` untouched and preserve existing v4 installations; no sudo/system changes.

## Known environment caveats

- No physical Steam Deck hardware was available. Real controller enumeration/hotplug, audio/input
  isolation, Gamescope/KWin/Gaming Mode, Prism instances/accounts/fullscreen and Minecraft launch
  remain unverified and are not implemented in M1.
- The upstream Rune workspace hello smoke is blocked by the `psychoscript` dependency auth mismatch
  (see `docs/REFERENCE-FINDINGS.md`); this does not affect building the pinned Rune dependency in
  this workspace. Keep the blocker visible in future audits rather than changing global git config.
