# DeckSplit native — progress

Hardware tests are only marked complete when run on actual Steam Deck hardware. M1.5 is
fixture-only; M2 adds a read-only Prism catalog and native preference persistence on the host,
but still performs no game launch and no real controller/device access. Actual Steam Deck/Prism
hardware validation remains pending.

## M0 — 2026-12-20 / initial audit commit

- **Status:** complete (reference audit/baseline delivered; one upstream Rune workspace smoke item
  is environment-blocked and recorded rather than hidden).
- **Implemented:** Completed read-only audit of `ref/rune`, `ref/partydeck` and
  `ref/decksplit-v043`; pinned Rune commit and PartyDeck tag/commit/submodule; recorded Rust/cargo/OS
  and license notices; documented Rune APIs/tooling, PartyDeck runtime extraction map, legacy v0.4.3
  canonical IDs/launch protocol/narrow bridge changes, and all known blockers in
  `docs/REFERENCE-FINDINGS.md` and `docs/BUILD.md`. Added `THIRD_PARTY_NOTICES.md` with MIT notices.
  `ref/` was not modified and no system/global git configuration was changed.
- **Tests executed (exact commands + results):**
  - `git -C ref/rune status --short` → clean; `git -C ref/rune rev-parse HEAD` →
    `711cf8162f4dd167c7c3a6d05b51ddc24c245e5d`.
  - `git -C ref/partydeck status --short` → clean; `git -C ref/partydeck rev-parse HEAD` →
    `f5168d47f6254d04127fbbcc4d5fd385e44bf24b`; `git -C ref/partydeck describe --tags --always` →
    `v0.8.7-f`; `git -C ref/partydeck submodule status` → `-55626e9554b1aa88aa90ff9d9a761a2aeb931ab6 deps/gamescope`.
  - `rustc --version` → `rustc 1.99.1 (58cf8f9c3 2026-10-13)`; `cargo --version` →
    `cargo 1.99.1 (5f94df478 2026-08-27)`; `uname -srmo` → `Linux 7.3.9-2-cachyos x86_64 GNU/Linux`.
  - `cd ref/decksplit-v043 && python3 -m unittest -v` → **27 tests OK** (fixture/mock tests; no
    real Steam Deck session).
  - `cd ref/rune && cargo run -p hello -- --snap /tmp/opencode/hello.png --scene on` → **blocked
    before build**: Cargo updates crates.io/git, then fails loading `psychoscript` pinned rev
    `8e22e3f360341c831c7483b6fa3589da310fd180` because the host global git rewrite maps
    `https://github.com/` to `git@github.com:` and SSH auth fails (`no authentication methods
    succeeded`). Global config/ref checkout left untouched.
- **Screenshot/tree artifacts:** none for M0 (no M1 app yet).
- **Actual hardware tests (or pending):** all hardware tests pending (no Steam Deck access in this
  environment).
- **Decisions/deviations:** Chose Rune's supported pinned git dependency rather than path/mirror
  overrides or replacing the framework; verified that the same pinned Rune rev builds and runs
  headless as a downstream dependency even though the upstream workspace `hello` is blocked by the
  unrelated optional `psychoscript` workspace fetch. No PartyDeck/legacy code copied in M0.
- **Known flaws:** Upstream Rune workspace hello smoke remains unverified; PartyDeck gamescope
  submodule is uninitialized; legacy tests are mocked/fixture only.
- **Next smallest task:** implement M1 native Rune fixture lobby using the pinned Rune dependency
  and pure `decksplit-core` state, then produce headless PNG/tree/script evidence for review.

## M1 — 2026-12-20 / workspace and fixture lobby

- **Status:** complete for the fixture lobby milestone (native UI, pure state/tests, headless
  PNG/tree/script evidence); hardware and real side effects are explicitly out of scope and pending
  review before M2+.
- **Implemented:** Created Rust workspace (`crates/decksplit-core`, `crates/decksplit-app`) pinned
  to Rune `711cf8162f4dd167c7c3a6d05b51ddc24c245e5d` with committed `Cargo.lock` and Rust 1.99.1
  toolchain pin. Pure core (`model.rs`, `lobby.rs`, `assignment.rs`, `validation.rs`, `geometry.rs`,
  `fixtures.rs`) implements fixture packs/players/controllers, remembered vs live controller
  identity matching, disconnected/unassigned/ambiguous states, explicit assignment capture/cancel/
  conflict/reassign and session-only ambiguous bindings, alias/server validation, layout geometry
  (2-player top/bottom or left/right; 4-player Automatic 2×2; 3-player Automatic pending hardware
  validation; explicit 3/4 choices disabled with reasons) and fixture Play validation/simulation.
  Embedded synthetic fixture `fixtures/lobby.json` via `include_str!`; no runtime `ref/`/user data
  access. Native Rune app (`main.rs`, `model.rs`, `scenes.rs`, `view.rs`, `ui.rs`,
  `lobby_view/*`, `modals/*`) provides original 1280×800 lobby optimized for keyboard/mouse with
  focus rings, Tab/Shift+Tab/Enter/Escape navigation, compact 800×600 focus auto-scroll, pack picker
  showing stable IDs and duplicate-name warning, remembered/disconnected/unassigned/ambiguous player
  rows, assignment capture/conflict/move modal, layout picker/previews, editable optional server
  with inline validation, preflight warnings vs blockers, nonblocking Controlify warning, settings/
  logs/about fixture dialogs, and fixture Play running/stop/failure/retry screens clearly labeled
  `FIXTURE SIMULATION`/`SIMULATION ONLY` with no real process launch or input masking. Added 14
  deterministic scenes, `scripts/headless/run.py` with 25 scenario JSON checks, and
  `scripts/headless/scenes.py` for 42 exact-pixel scene artifacts. Source files kept under 500 lines
  by module splitting (largest Rust module ~425 lines). `.gitignore` excludes `target/`, `ref/`,
  generated artifacts and private files; existing v4 installation/ref checkouts untouched.
- **Tests executed (exact commands + results):**
  - `cargo fmt --all -- --check` → clean.
  - `cargo test --workspace --locked` → **23 passed** (4 core unit geometry tests + 19 integration
    tests in `crates/decksplit-core/tests/state.rs`; app crate 0 unit tests).
  - `cargo clippy --workspace --all-targets --locked -- -D warnings` → clean, no warnings.
  - `cargo build -p decksplit-app --locked` → built `target/debug/decksplit-app`.
  - `cargo build --release --locked` → release build succeeded (69 crates compiled, 1m12s;
    `target/release/decksplit-app`). Release binary is the normal GUI build (Rune headless/tooling
    flags are available in debug builds; release `tooling` was not enabled in M1).
  - `python3 scripts/headless/run.py` → **25/25 scripted headless checks passed**, covering pack
    select/duplicate stable ID, layout Left/Right, compact 800×600 focus auto-scroll, invalid/valid
    server typing, assignment cancel/confirm/conflict/move, ambiguous capture + session-only
    assignment, no-packs blocked Play, Play running/stop/failure/retry, Escape closes modal/stops
    session, Tab/Shift+Tab/Enter focus, settings reset, across 1280×800, 1280×720 and 800×600 where
    specified.
  - `python3 scripts/headless/scenes.py` → **42/42 scene artifacts rendered at scale 1**; PNG
    header dimensions match each size and tree viewport/scale verified (`scale == 1.0`).
  - `./target/debug/decksplit-app --list-scenes` → lists all 14 scenes (`default`, `four-players`,
    `no-packs`, `ambiguous`, `disconnected`, `warning`, `assignment`, `assignment-conflict`,
    `running`, `launch-failure`, `pack-picker`, `settings`, `logs`, `about`).
- **Screenshot/tree artifacts:** Generated (ignored by git) under `artifacts/m1/`:
  - `artifacts/m1/screenshots/<scene>-<size>.png` and `artifacts/m1/trees/<scene>-<size>.json`:
    14 scenes × {1280×800, 1280×720, 800×600} = 42 PNG/tree pairs at exact logical pixels
    (`--scale 1`), manifest `artifacts/m1/scenes-manifest.json`.
  - `artifacts/m1/scripts/<case>-<size>.png` / `.json` + `manifest.json`: 25 scripted interaction
    checks at exact logical pixels. Representative final images inspected (default 1280×800,
    four-players 800×600 compact scroll, assignment-conflict 1280×720, plus scripted outputs);
    earlier scene/modals/sessions across all three sizes were also visually inspected. Headless
    rendering used Vulkan RADV on this host.
- **Actual hardware tests (or pending):** all hardware tests pending (no physical Steam Deck
  access). M1 intentionally has no real controller enumeration, global input capture, Prism access,
  Gamescope/KWin/Bubblewrap, Gaming Mode, account, fullscreen, process supervision or Minecraft
  launch; those remain M2+ and hardware-matrix items H01–H20.
- **Decisions/deviations:** Pinned Rune as a single git dependency rather than modifying/using the
  reference checkout at runtime; kept pure state/geometry/validation in `decksplit-core` with no
  Rune or OS types; chose fixture controller identity as opaque persistent keys (`serial:...`) or
  session-only `live:...` for ambiguous devices, never auto-assigning identity-less devices; kept
  Play simulation clearly labeled and blocked by validation blockers while warnings remain
  nonblocking; limited explicit 3/4-player layouts to Automatic pending hardware validation; used
  `--scale 1` for committed-size PNG evidence so dimensions match logical targets; split modules
  to keep files under the 500-line engineering target; added `artifacts/` to `.gitignore` so visual
  evidence stays reviewable without bloating git.
- **Known flaws:** No real hardware/runtime validation; release build lacks headless tooling flags
  (debug used for verification); 800×600 uses scrolling to keep all controls reachable (verified
  focus scroll); 3-player layout is provisional; upstream `ref/rune` workspace hello smoke remains
  environment-blocked as recorded in M0; legacy tests remain fixture/mock only. Fixture UI strings
  and fixture data are synthetic, not a claim of final product visual polish.
- **Next smallest task:** stop for user review of M1. After approval, begin M2 (read-only Prism
  catalog and persisted harmless preferences) without changing the existing v4 installation or
  enabling any game launch/controller/runtime side effects.

## M1.5 — 2026-12-20 / neutral console lobby redesign (fixture review)

- **Status:** complete for user review of the fixture-only lobby redesign; real Steam Deck hardware,
  gamepad input, SteamOS accessibility/AT-SPI and M2+ features remain pending/out of scope.
- **Commit(s) / Rune pin:** M1.5 changes on top of M0 `6b20ea2` and M1 `7be0827`; Rune pin unchanged
  at `711cf8162f4dd167c7c3a6d05b51ddc24c245e5d` (`Cargo.lock` unchanged, no new dependencies).
- **Baseline build/test commands and results (captured before UI refactor):**
  - `cargo fmt --all -- --check` → clean; `cargo test --workspace --locked` → **23 passed**
    (4 core unit geometry + 19 integration); `cargo clippy --workspace --all-targets --locked -- -D
    warnings` → clean; debug and release builds succeeded.
  - Baseline screenshots/trees inspected: `artifacts/m1.5/before/B01-default-1280x800.png`,
    `B01-four-1280x800.png`, `B01-default-1280x720.png`, `B01-default-800x600.png` (plus JSON trees).
    They confirmed the old green dashboard/headerless hierarchy, technical stable-ID text, large
    Preflight panel and inactive lower half targeted by the redesign.
  - Action inventory preserved from M1: pack selection/duplicate stable ID and Open Prism simulation;
    player roster with assigned/remembered/disconnected/unassigned/ambiguous status; fixture
    controller capture/cancel/confirm/conflict/move/session-only assignment; layout choices and
    Automatic resolution; optional server validation; settings/logs/about/reset/fixture failure
    toggle; fixture Play running/stop/failure/retry. The M1 "Remove" action (which only unassigned a
    controller) is now labelled **Unassign controller** with explicit non-destructive wording; no
    player deletion/profile mutation was added.
- **Implemented sections / files:**
  - Pure core: extended `geometry.rs` with `PreviewFit`/`PreviewRect` aspect-fit mapping; added
    `palette.rs` (`PaletteAssignment` stable 4-slot PlayerId mapping), `roster.rs` (`swap_positions`,
    `active_position`, fixture reconnect helpers, capped `add_player`), and `ServerDraft` in
    `validation.rs`; re-exported from `lib.rs` with unit tests.
  - Native app: new `theme.rs` neutral charcoal/mint/player-color tokens, `ui.rs` responsive modes and
    shared widgets/icons, `model.rs` overlays/subviews/drafts/one-time deterministic initial focus
    poll, `actions.rs` fixture actions plus `labels.rs` presentation helpers, `view.rs` shell/modal
    layer, split `lobby_view/` (header, pack strip, players/cards/join, actual-geometry preview,
    layout controls, connection row, sticky footer) and `modals/` (shared dialog shell, pack picker,
    menu + settings, logs/about, issues, connection draft, join, player details main/assign/swap/
    swap-confirm, simulated session/failure). `scenes.rs`/`main.rs` now register 28 deterministic
    scenes. All source files remain under 500 lines (largest app file 497; `actions.rs` split to stay
    under the guideline).
  - Added fixture-only join/add waiting player flow, explicit two-step swap positions
    (confirm/cancel; order only), interactive preview regions opening the same details workflow as
    cards, LAN/server draft dialog with Cancel swallowing edits, Settings menu entry for
    Logs/About, footer readiness + Details dialog, and clear disabled reasons. Open Prism remains an
    explanation dialog that starts nothing.
- **Existing actions preserved (and deviations):** All M1 fixture actions remain functional and are
  covered by core tests or scripted headless checks. Deviations: assignment now lives inside the
  player details workflow (Main → Assign); Logs/About are reached through the Settings menu;
  server editing moved from a permanent field to a draft/apply/cancel dialog; Play is a disabled
  button with an explicit blocker reason when invalid (so blocked clicks are not logged as a Play
  attempt, while Details shows the ordered blockers/warnings); the former "Remove" button is renamed
  "Unassign controller" to match its real non-destructive behavior. Explicit 3/4-player layouts
  remain Automatic-only with reasons pending hardware validation.
- **New tests and actual results (final commands executed):**
  - `cargo fmt --all -- --check` → clean.
  - `cargo test --workspace --locked` → **31 passed** (12 core unit tests: geometry/preview fit,
    palette stability/reuse, ServerDraft validation, roster swap/add/reconnect + 19 integration
    tests in `crates/decksplit-core/tests/state.rs`; app crate 0 unit tests).
  - `cargo clippy --workspace --all-targets --locked -- -D warnings` → clean, no issues.
  - `cargo build -p decksplit-app --locked` → debug binary built; `cargo build --release --locked` →
    release build succeeded (2 crates recompiled, 2.9 s cached). `./target/debug/decksplit-app
    --list-scenes` → **28** scenes (`default`, `left-right`, `four-players`, `three-players`,
    `one-player`, `no-players`, `no-packs`, `ambiguous`, `disconnected`, `warning`, `long-names`,
    `swapped`, `player-details`, `player-swap`, `swap-confirm`, `assignment`, `assignment-conflict`,
    `join`, `connection`, `issues`, `open-prism`, `menu`, `running`, `launch-failure`, `pack-picker`,
    `settings`, `logs`, `about`).
  - `python3 scripts/headless/scenes.py` → **87/87 scene artifacts** rendered at scale 1
    (28 scenes × {1280×800, 1280×720, 800×600} + default/four-players/left-right at 1920×1080); PNG
    dimensions, tree viewport and `scale == 1.0` verified.
  - `python3 scripts/headless/run.py` → **50/50 scripted headless checks passed**, covering pack
    select/duplicate stable ID/picker disambiguation, layout selection vs focus-only, compact
    800×600 focus auto-scroll, server draft invalid/disabled Apply/cancel/valid apply/LAN apply,
    assignment cancel/confirm/conflict confirm/conflict move, ambiguous capture + session-only,
    swap confirm + Escape step-back/cancel, join add+assign + four-player cap, settings reset and
    reconnect, menu → logs, logs clear, about, Open Prism simulation, Escape modal/region/subview
    focus restore, region-opened details, details keyboard focus + compact body scroll, unassign,
    directional arrows, modal focus trap, issues duplicate diagnostic + advisory warning + blocked
    no-packs details, Play running/stop/failure/retry/Escape/dismiss, and compact 800×600 sessions.
- **Baseline and final screenshot/tree paths (acceptance matrix):**
  - Baseline B01: `artifacts/m1.5/before/B01-*.png`/`.json`.
  - Final acceptance copies (gitignored): `artifacts/m1.5/final/acceptance/` and manifest
    `acceptance-matrix.json`:
    - `S01.png` (default 2-player 1280×800), `S02.png` (left/right), `S03.png` (4 players),
      `S04.png` (3-player Automatic), `S05.png` (1 player), `S06-no-players.png`,
      `S06-no-packs.png`, `S07.png` (default 1280×720), `S08.png` (4 players 1280×720),
      `S09.png` (default 800×600), `S10.png` (4 players 800×600),
      `S11.png` (player details keyboard focus),
      `S12.png` (invalid server draft), `S13-disconnected.png`, `S13-ambiguous.png`,
      `S14-warning-advisory.png`, `S14-blocker-no-packs.png`, `S14-warning-details.png`,
      `S15-running.png`, `S15-failure.png`, `S15-ended-logs.png`, `S16.png` (1920×1080),
      `S17-long-names.png`, `S17-pack-duplicates.png`;
      `before-after-default-1280x800.png` and `before-after-four-1280x800.png`.
  - Full generated evidence: `artifacts/m1.5/final/scenes/screenshots/<scene>-<size>.png` and
    `trees/<scene>-<size>.json` + `scenes-manifest.json` (87); `artifacts/m1.5/final/scripts/`
    `*.png`/`.json` + `manifest.json` (50).
  - Visual review performed at full size across the key matrix and 800×600 modals/sessions; fixes
    applied: compact 800×600 player-details body now scrolls with an anchored Close action instead of
    clipping; narrow preview uses the full 352×220 preview width; 3-player Automatic resolution line
    no longer truncates beside its advisory note; session start/failure/stop/retry and fixture reset
    restore valid focus; Escape from swap confirmation steps back to the swap list.
- **Actual hardware tests (or pending):** not performed (no physical Steam Deck available). Real
  controller enumeration/button capture, gamepad navigation mapping, Gamescope/KWin/Bubblewrap,
  SteamOS OSK, AT-SPI/screen-reader validation, Prism/Minecraft launch and server network behavior are
  pending M2+ hardware work. Rune's headless script tool used here supports pointer/keyboard/text
  events only; fixture controller buttons are simulated via explicit in-app fixture actions, not
  claimed as real gamepad support.
- **Known flaws / unsupported Rune API or environment:**
  - 800×600 uses one scroll area below the compact header and above the sticky footer; lower preview
    / connection controls require scrolling, and focus auto-scroll is verified but static first-view
    screenshots show the preview partly below the fold. Player details on 800×600 scroll their body.
  - 1920×1080 keeps the content width capped at 1520 with restrained card/preview sizing, leaving
    extra vertical breathing room between the main composition and sticky footer; no giant cards or
    horizontal stretch.
  - Release binary retains Rune's normal GUI-only build (headless flags require debug/tooling);
    verification uses the debug binary. Upstream `ref/rune` workspace `hello` remains blocked by the
    M0-recorded `psychoscript` SSH/git rewrite environment issue; `ref/` was not modified.
  - Long names/controllers are intentionally truncated on cards/preview with full friendly values in
    accessible labels/details; no separate "remove player" action was invented beyond M1's unassign
    controller semantics.
- **Confirmation:** Fixture only. No real Prism/user data access, process launch, controller device
  access/masking, Gamescope/Bubblewrap/KWin integration, network request, system change or M2 work
  was added; `ref/` and old v4 installation are untouched; generated artifacts remain gitignored.
- **Next:** stop for user review of M1.5. Implement M2 only after approval.

## M2 — 2026-12-20 / read-only Prism catalog and native preferences

- **Status:** complete for the host-verifiable M2 scope (read-only Prism discovery, native
  persistence, fixture-root and headless evidence). Real Steam Deck/real Prism data validation is
  pending because no physical Deck or real user Prism root is available here; no game launch,
  controller discovery or runtime isolation was added.
- **Commit(s) / Rune pin:** M2 changes on top of M1.5 `daa8bfb`; Rune pin unchanged at
  `711cf8162f4dd167c7c3a6d05b51ddc24c245e5d`. No framework switch or system config change; only
  existing workspace dependencies `serde`/`serde_json` are used by the new `decksplit-prism` crate.
- **Implemented:**
  - New pure/std `crates/decksplit-prism` crate (no Rune, no filesystem access from
    `decksplit-core`): root resolution (`--root` > `DECKSPLIT_ROOT` >
    `~/partydeck-minecraft`), managed `PrismLauncher/instances` and icons paths, safe component
    checks, portable `PrismLauncher`/`prismlauncher` detection (missing/ambiguous reported without
    guessing) and detached `launch_prism` of only the detected executable.
  - Read-only catalog scanner (`scan_catalog`): skips symlinked/unsafe/malformed instances with
    actionable `CatalogIssue`s; reports explicit missing root/Prism/instances states; parses
    `instance.cfg` (`name`, `iconKey`/`icon`) and `mmc-pack.json` (Minecraft version, Fabric/Quilt/
    NeoForge/Forge/LiteLoader loader labels, warnings); validates safe icons (PNG/JPEG/SVG magic,
    1 MiB max, no symlinks/size abuse); sorts deterministically; excludes `decksplit-` generated IDs
    and IDs registered in legacy `<root>/decksplit-v4.json` (malformed/missing legacy nonfatal);
    keeps duplicate display names distinguishable by stable instance ID; `controlify` remains
    `None`/unknown for real packs rather than guessed.
  - Versioned native preferences (`decksplit-native.json`, schema 1) separate from legacy
    `decksplit-v4.json`: `last_base_id`, per-pack `layout` and optional `server`, reserved player/
    controller binding fields for M3. Schema/id/server/alias validation; locked, fsynced,
    `0600` temp-file + rename atomic saves; existing invalid, future-schema or unsupported files
    are reported and never overwritten; saving does not create a missing root.
  - Native app integration: CLI `--root`/`DECKSPLIT_ROOT` live launch mode with background catalog
    worker and generation/root tokens so stale scans are ignored; default fixture scenes keep M1.5
    exact no-I/O behavior and synthetic catalog scenes preview all states without I/O. Live header
    shows `Read-only Prism`; pack strip shows scanned pack metadata, safe custom icons, Open Prism,
    Change and a catalog status row (summary, root/source, native prefs, stale/issue details,
    Refresh). Missing/stale/invalid/prefs-error states have specific nonblocking diagnostics or
    blockers; Controlify unknown is a nonblocking core warning; pack picker lists base instances
    only, disambiguates duplicates by ID and labels unknown Controlify. Live switching remembers
    outgoing per-pack layout/server and applies the incoming pack's saved prefs; layout/server
    changes persist with global last pack. Settings/Logs/About/readiness details expose catalog/
    prefs technical details; Open Prism launches only the detected portable executable or shows an
    error modal; Play remains clearly labeled fixture simulation. Core Controlify `None` warning
    added with tests.
  - Synthetic fixture root `fixtures/prism-root/` (duplicate names, PNG icons, renamed base,
    generated-prefix and legacy-registered clones, malformed instance, harmless executable stand-in)
    plus README; tests/headless live cases always copy it to a temporary root first.
- **Tests executed (exact commands + results):**
  - `cargo fmt --all -- --check` → clean (after running `cargo fmt --all`).
  - `cargo test --workspace --locked` → **49 passed**: 1 app unit test (stale generation token +
    missing last-pack fallback), 12 `decksplit-core` unit tests, 20 core integration tests, 7 prism
    catalog integration tests, 6 prism preference tests, 3 prism root tests. Added core test
    `unknown_controlify_status_is_nonblocking_warning`.
  - `cargo clippy --workspace --all-targets --locked -- -D warnings` → clean, no issues.
  - `cargo build -p decksplit-app --locked` and `cargo build --release --locked` → verified debug
    and release builds; debug binary used for headless checks as before.
  - `cargo test -p decksplit-prism --locked` → 16 prism tests passing (included in workspace total).
  - `./target/debug/decksplit-app --list-scenes` → **38** scenes (28 M1.5 + 10 catalog:
    `catalog-ready`, `catalog-loading`, `catalog-missing-root`, `catalog-missing-prism`,
    `catalog-missing-instances`, `catalog-stale`, `catalog-invalid`, `catalog-prefs-error`,
    `catalog-pack-picker`, `catalog-open-prism`).
  - `python3 scripts/headless/scenes.py` → **117/117 scene artifacts** at scale 1 (38 scenes ×
    {1280×800, 1280×720, 800×600} + default/four-players/left-right at 1920×1080); PNG dims, tree
    viewport and `scale == 1.0` verified.
  - `python3 scripts/headless/run.py` → **71/71 scripted headless checks passed**: 49 existing
    fixture interaction cases preserved + 13 synthetic catalog UI/readiness/settings cases + 9 live
    `--root` cases. Live cases use a temporary copy of `fixtures/prism-root` with `--realtime` and
    verify: real scan ready with 4 base packs/2 clones hidden/1 invalid issue; picker excludes
    generated/legacy IDs and labels duplicate stable IDs + unknown Controlify; per-pack layout+
    server switching restores values and persists `decksplit-native.json` (mode `0600`, schema 1,
    global last pack); in-session Refresh after adding a base instance discovers 5 packs; Open Prism
    succeeds via the harmless executable and logs it; missing executable shows an alert error modal;
    invalid/future prefs are reported and original bytes are never overwritten; missing root is not
    created and blocks Play; legacy `decksplit-v4.json` bytes and the repo fixture root remain
    untouched (digest checked before/after).
- **Screenshot/tree artifacts:** Generated (gitignored) under `artifacts/m2/final/`:
  - `artifacts/m2/final/scenes/screenshots/<scene>-<size>.png` and `trees/<scene>-<size>.json` +
    `scenes-manifest.json` (117).
  - `artifacts/m2/final/scripts/<case>-<size>.png` / `.json` + `manifest.json` (71), including
    `live_ready-1280x800.*`, `live_picker-*`, `live_prefs_switch-1280x800.*` (custom PNG icon visible
    in `live_prefs_switch` screenshot), `live_refresh-*`, `live_open_prism*`,
    `live_invalid_prefs-*`, `live_missing_root-*`.
  - Visually inspected representative catalog states at 1280×800/1280×720/800×600: catalog ready,
    stale, missing states, invalid scan, prefs error, picker duplicate/unknown labels, Open Prism
    dialog, live settings card and compact About scrolling; fixed compact About clipping (scrollable
    detail card) and live Settings height (scrollable body with anchored Done), and separated
    picker Controlify text so stable IDs remain fully readable at 800×600.
- **Actual hardware tests (or pending):** not performed (no physical Steam Deck/real Prism host
  available). Real Prism root/instances, real PNG/JPEG/SVG icon decoding on Deck, actual portable
  Prism executable launch, SteamOS paths and legacy v4 coexistence remain pending hardware
  validation. No Minecraft/Java/Gamescope/Bubblewrap/input approval or game launch was added; Play
  remains fixture simulation and controller discovery remains fixture-only until M3.
- **Decisions/deviations:** Kept live `--root`/`DECKSPLIT_ROOT` resolution and managed root layout
  `<root>/PrismLauncher`, `<root>/PrismLauncher/instances`, `<root>/decksplit-native.json`; chose
  pure Rust read-only parser with synthetic fixture root over bridging legacy Python; kept legacy
  v4 strictly read-only for generated-ID exclusion; left `controlify` unknown for real catalog
  packs until mod metadata scanning (M6) rather than guessing; split large app modules
  (`catalog.rs`/`catalog_runtime.rs`, `catalog_actions.rs`) and kept all source files under 500
  lines (largest `lobby_view/players.rs` 497).
- **Known flaws / limitations:** No real Deck/real Prism data test yet; live player/controllers are
  still deterministic fixture data until M3; Controlify status stays unknown for real packs and only
  produces a nonblocking warning; icon decoding is limited by Rune image support/size check and
  SVG support depends on Rune features; `Open Prism` launch uses detached child reaping and was
  verified with a harmless shell stand-in only; release binary still lacks Rune headless tooling
  flags (debug used for evidence); upstream `ref/rune` workspace hello remains environment-blocked
  as recorded in M0. 800×600 scrolls long bodies/lists as designed; no game launch.
- **Confirmation:** Read-only Prism scanning and separate native preferences only. Existing
  `decksplit-v4.json`, Prism metadata, `ref/`, fixture root and legacy installation were not
  modified; generated artifacts stay ignored by git; no controller/device, Gamescope/KWin/Bubblewrap
  or network/Minecraft side effects were added.
- **Next smallest task:** stop for user review of M2; next milestone M3 real controller
  discovery/remembered assignment (no game launch), or first perform the pending read-only check on
  the user's Deck with a copy of their real Prism root.
