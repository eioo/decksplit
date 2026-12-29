# DeckSplit native — progress

Hardware tests are only marked complete when run on actual Steam Deck hardware. M1.5 is
fixture-only; M2 adds a read-only Prism catalog and native preference persistence on the host;
M3 adds read-only controller discovery/navigation; M4 adds runtime isolation verified locally in
direct-bwrap test mode; M5 adds the maintained explicit-player bridge, session coordinator and app
live Play preparation/launch/cancel/return verified on the host with temporary fixtures, fake
Prism/Java and direct-bwrap slots. Post-M5 adds automatic latest stable Prism Launcher download and
safe extraction into `<root>/PrismLauncher` on live start when the portable executable is missing,
host-verified against live GitHub and a temporary missing-root run. Post-M5 follow-up fixes add
exact Controlify metadata detection, Start controller quick-connect, unfocused-window input gating,
automatic Gamescope-to-direct fallback, and the default `data` root with legacy-folder migration.
Actual Steam Deck/Prism/Gamescope/Minecraft hardware validation remains pending.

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

## M3 — 2026-12-20 / live controller discovery, remembered assignments and navigation

- **Status:** complete for the host-verifiable M3 scope (read-only Linux controller discovery,
  opaque fingerprint matching, remembered preference sync, app-level controller navigation and
  replay/hotplug coverage). No physical Steam Deck or real external controller was available, so
  real Deck built-in + external discovery, physical hotplug timing, real evdev capture/navigation
  and "no input leaking during capture" remain pending hardware validation. No game launch or
  device grab/permission/global input change was added.
- **Commit(s) / Rune pin:** M3 changes on top of M2 `33b2b73`; Rune pin unchanged at
  `711cf8162f4dd167c7c3a6d05b51ddc24c245e5d`. No framework switch or system/global config change.
  Added workspace crate `decksplit-platform` using only std plus cached `libc 0.2` (read-only
  nonblocking evdev fcntl) and existing `serde`/`serde_json`.
- **Implemented:**
  - New `crates/decksplit-platform` crate: read-only Linux sysfs discovery with bounded,
    symlink/escape-safe metadata reads; grouping by canonical physical parent with gamepad primary
    selection, keyboard/mouse/hidraw/js sibling collection; virtual/uinput/BUS_VIRTUAL and Steam
    Input duplicate classification (built-in Steam Deck controller stays distinct); pure SHA-256
    domain `decksplit-controller-v1` fingerprints — `uniq` to `serial`/`Unique serial` or
    MAC-like `unique`/`Bluetooth identity` at confidence 100, `phys` fallback to `port`/`USB port +
    model` at confidence 60, no reliable identity to `identity: None` plus weak opaque `model_hint`
    that is never auto-bound; labeled replay fixture loader (7 fixtures under
    `fixtures/controllers/`) and read-only nonblocking evdev decoder/reader with hat/axis/button
    handling and no grabs, permission changes or global key injection.
  - Core M3 additions: pure `controller_nav` state machine (deadzone 0.55, repeat delay 0.40 s,
    interval 0.14 s, new-press edge detection, FocusNext/FocusPrevious/Confirm/Back/Refresh);
    matching confidence/attention helpers (`Reliable`, `PortFallback`, `SessionOnly`, `Ambiguous`,
    `Conflict`, `Disconnected`, `NoController`); conflict never shares one controller across
    players; port-fallback warning; friendly stored binding `label` for disconnected controllers;
    exact binding-key split/round-trip helpers. Existing M0–M2 fixture behavior and tests preserved.
  - Native preferences schema 1 extended for remembered identity: `players` and
    `controller_bindings` (`fingerprint_kind`, opaque `fingerprint`, `player_id`, friendly `label`)
    round-trip atomically at mode `0600`; validation still rejects exact duplicate
    `(kind, fingerprint, player)` triples and allows the same fingerprint to be stored for two
    players so core surfaces `Conflict` rather than silently sharing input; invalid/future prefs
    remain protected and never overwritten.
  - App controller runtime split into `controller_worker.rs` (background discovery/replay/input
    worker, inbox and Waker wakeups; host/evdev scans every 200 ms, replay reload every 80 ms) and
    `controller_runtime.rs` (snapshot reconciliation, live prefs, capture/nav dispatch). Virtual and
    Steam Input duplicate controllers are ignored with an opaque log note, never given a second
    slot; connect/disconnect/re-match/discovery-issue events are logged with friendly labels only
    (never raw serials, MACs or device paths). Live prefs are applied once on first result; missing
    prefs keeps default sample players but clears bindings; live assign/unassign/add-player persist
    players and bindings. Live Assign waits for a deliberate new button press on a connected
    physical controller; held/repeat/release events are ignored for capture/navigation and buttons
    stay suppressed until release; tapping a live status row cannot fake capture. Fixture capture
    rows remain clickable fixture stand-ins. App-level navigation maps controller actions to Rune
    focus APIs and semantic Enter activation, never OS-level key injection.
  - Live UI/docs/scenes: Settings controllers card with source/summary/items/issues and live
    Rescan; footer controller hint only in live mode with connected controllers; live header
    states controllers are read-only/live; Issues includes controller summary and discovery
    diagnostics; Join/details/About/Logs wording updated for M3; three new synthetic scenes
    `controller-conflict`, `controller-port`, `controllers-virtual`. CLI accepts
    `--controllers-fixture PATH`, `--controllers-fixture=PATH` or `DECKSPLIT_CONTROLLERS_FIXTURE`
    to replay controller fixtures; without one, live mode uses read-only host sysfs/evdev. Fixture
    scenes still perform no device/file I/O.
- **Tests executed (exact commands + results):**
  - `cargo fmt --all -- --check` → clean.
  - `cargo test --workspace --locked` → **76 passed**: 7 app unit tests (stale catalog generation;
    replay hotplug/reorder/reconnect; virtual/ambiguous filtering; port fallback/conflict;
    live prefs round-trip without raw serial; live capture held/repeat suppression; nav back/refresh
    precedence); 17 `decksplit-core` unit tests; 20 core `tests/state.rs` integration tests; 5 core
    `tests/matching.rs` tests; 6 `decksplit-platform` unit tests (SHA-256 vectors, input decode/hat/
    axes, fixture validation, sysfs grouping/path safety); 5 platform `tests/replay.rs` fixture
    tests; 16 `decksplit-prism` tests (7 catalog, 6 preferences, 3 root).
  - `cargo clippy --workspace --all-targets --locked -- -D warnings` → clean, no issues.
  - `cargo build -p decksplit-app --locked` and `cargo build --release --locked` → debug and release
    builds succeeded; debug binary used for headless evidence as before.
  - `./target/debug/decksplit-app --list-scenes` → **41** scenes (28 fixture + 10 catalog + 3 M3
    controller scenes: `controller-conflict`, `controller-port`, `controllers-virtual`).
  - `python3 scripts/headless/scenes.py` → **126/126 scene artifacts** rendered at scale 1
    (41 scenes × {1280×800, 1280×720, 800×600} + default/four-players/left-right at 1920×1080); PNG
    dimensions, tree viewport and `scale == 1.0` verified.
  - `python3 scripts/headless/run.py` → **83/83 scripted headless checks passed**: 66 fixture/
    synthetic checks (all 62 M2 fixture/catalog cases preserved plus `controller_conflict` at
    1280×800/800×600, `controller_port`, `controllers_virtual`) + 17 live `--root` cases. All live
    cases use temporary copies of `fixtures/prism-root` and replay JSON (repository fixture digests
    are checked unchanged before/after); fixture-mode preseeded `decksplit-native.json` files use
    opaque hashed fingerprints (mode `0600`). New M3 live cases verify: Settings controller card/
    source/summary/owners; hotplug reorder (rewriting temp replay to reordered event41/42, an empty
    snapshot, then reordered again) with disconnect/re-match/connect logs and two remembered
    connected players; conflicting stored bindings for one fingerprint surface two conflicts/blocks
    and persist untouched; port-fallback remembered binding warns instead of blocking and stores
    kind/fingerprint without raw USB path; virtual duplicate is ignored in Settings and logged,
    physical controller stays single; ambiguous identity-less controllers stay unassigned and are
    never persisted; live Assign waiting dialog stays non-pressable status rows with safe Back
    focus and does not persist a binding on row tap. Existing M2 live checks preserved (ready scan,
    picker, per-pack prefs switch, refresh, Open Prism success/failure, invalid prefs protection,
    missing root blocked, legacy v4/harmless executable untouched). Invalid prefs now leave
    controllers unbound, so Play is blocked by "Assign at least one connected controller" while
    catalog use remains available (verifier updated).
- **Screenshot/tree artifacts:** Generated (gitignored) under `artifacts/m3/final/`:
  - `artifacts/m3/final/scenes/screenshots/<scene>-<size>.png` and `trees/<scene>-<size>.json` +
    `scenes-manifest.json` (126).
  - `artifacts/m3/final/scripts/<case>-<size>.png` / `.json` + `manifest.json` (83), including
    `live_ready-1280x800.*`, `live_settings_controllers-1280x800.*`,
    `live_hotplug_reorder-1280x800.*`, `live_conflict_preseed-1280x800.*`,
    `live_port_fallback-1280x800.*`, `live_virtual_settings-1280x800.*`,
    `live_virtual_logs-1280x800.*`, `live_ambiguous-1280x800.*`,
    `live_assign_waiting-1280x800.*`.
  - Visually inspected representative new M3 states at 1280×800: `controller-conflict`,
    `controllers-virtual` (Settings card with 1 ignored virtual), `live_settings_controllers` and
    `live_assign_waiting` (waiting status rows, safe Back, no capture result); checked compact
    800×600 trees for conflict/port/virtual settings wrapping.
- **Actual hardware tests (or pending):** not performed (no physical Steam Deck or real external
  controller available). Pending hardware validation: real Steam Deck built-in controller plus
  external controller discovery/grouping, sysfs hotplug/event-node reorder on reconnect, real
  read-only evdev button/stick/hat navigation and deliberate capture, release/repeat suppression
  and no input leaking into other app actions, and restart restoring remembered assignments. No
  device grabs, permission changes, udev/system config or global key injection were added. No
  Minecraft/Java/Gamescope/Bubblewrap launch or legacy v4 mutation.
- **Decisions/deviations:** Chose dependency-free SHA-256 plus domain versioning and fixed evidence
  confidence (serial/unique 100, port 60) over storing raw identifiers; persisted only opaque
  fingerprints and friendly labels. Virtual/Steam Input duplicates are filtered from slots and
  logged, while the built-in Steam Deck controller stays physical. Identity-less controllers are
  never auto-bound or persisted. Replay worker polling is intentionally simple (reload every 80 ms,
  compare scan every 200 ms) and replay fixtures carry metadata only; headless scripts therefore
  verify live discovery/reconciliation/waiting dialog, while held/repeat capture and nav state
  transitions are covered by pure/app unit tests. `controller_runtime.rs` was split into worker
  and reconciliation modules (442/242 lines, both under 500). Invalid prefs clear bindings by
  design rather than retaining fixture bindings, so Play is blocked by missing controller
  assignment (not by the prefs warning itself).
- **Known flaws / limitations:** No physical Deck/controller validation yet; real evdev input
  mapping is limited to basic D-pad/left-stick/A/B/X buttons and hat/axis decoding (no remapping
  or full controller glyphs); live capture/navigation cannot be injected through the Rune replay
  fixture format (unit-tested instead); virtual detection uses bus/name/heuristic plus overrides;
  release binary still lacks Rune headless tooling flags (debug used for evidence); upstream
  `ref/rune` workspace hello remains environment-blocked as recorded in M0; Play remains fixture
  simulation and no runtime isolation or game launch exists until M4/M5.
- **Confirmation:** Read-only sysfs/evdev discovery and input, opaque local hashed fingerprints,
  native preferences schema 1 updates and app-level semantic navigation only. Prism metadata,
  legacy `decksplit-v4.json`, `ref/` and repository fixtures were not modified; live runs/headless
  checks use temporary root and controller fixture copies; generated artifacts stay ignored.
- **Next smallest task:** stop for user review of M3. Before or alongside M4 runtime work, run the
  pending physical Steam Deck controller validation (built-in + external controller discover/
  assign, restart/reorder restore, capture with release and no input leakage).

## M4 — 2026-12-21 / runtime extraction and harmless isolation (partial: host-verified)

- **Status:** partial / host-verified. Extracted runtime contract, supervision, CLI and harmless
  direct-bwrap two-slot isolation are implemented and tested on the host. Real Gamescope nested
  display/panel validation, KWin DBus script integration, Desktop/Gaming Mode focus/return flow and
  physical Steam Deck/controller isolation remain pending because `gamescope` is absent and no
  physical Deck/controllers were available. No Minecraft/Java launch was added (M5).
- **Implemented:** Added Rune-independent `crates/decksplit-runtime` crate (no `ref/` runtime
  dependency) extracting PartyDeck `v0.8.7-f` launch contract with attribution:
  - `src/plan.rs`, `src/validate.rs`, `src/error.rs`: pure planner for Gamescope `-W/-H`,
    `--backend=sdl`, `--display-index`, KBM flags, Bubblewrap `--die-with-parent`,
    `--dev-bind / /`, `--tmpfs /tmp`, `--tmpfs /dev/input`, per-slot assigned evdev/js sibling binds,
    masked hidraw `/dev/null` binds and SDL environment (`SDL_VIDEODRIVER=wayland`,
    `SDL_JOYSTICK_HIDAPI=0`, `ENABLE_GAMESCOPE_WSI=1`, plus panel slot env); excludes
    Proton/UMU/Goldberg/Steam-runtime wrappers/overlays. Geometry and panel rectangles come from
    `decksplit-core` (`compute_layout`); includes `PadFilter` (default `NoSteamInput`), explicit
    `DisplayBackend::Gamescope` and `DisplayBackend::DirectBwrap` host-test mode, AppImage bwrap
    preference, pre-spawn validation for missing dependencies/executables/cwd/stale device paths
    and sanitized summaries (env keys only, never paths/values).
  - `assets/splitscreen_kwin.js` and `assets/splitscreen_kwin_vertical.js`: copied verbatim from
    PartyDeck `res/` with `assets/PROVENANCE.md` and `THIRD_PARTY_NOTICES.md`; `src/kwin.rs`
    embeds them and plans KWin DBus script start/stop and Gaming Mode `kwin_wayland` wrapper
    commands without executing them during host tests.
  - `src/process.rs` + `src/supervisor.rs`: owned process groups (`process_group(0)`), SIGTERM,
    grace wait, SIGKILL only the owned group after timeout, reverse-order slot cleanup, bounded
    reaping, per-slot failed-slot reporting/log files and sanitized session manifests. Observed
    `bwrap --die-with-parent` alone is insufficient for stubborn descendants (bwrap exits on
    SIGTERM while inner child survives); supervision catches lingering group ownership and
    force-kills after timeout. Stop timings are configurable (`grace_ms`/`kill_ms`).
  - `src/bin/decksplit-runtime-cli.rs` with `src/cli/{mod,options,request}.rs`: checkable CLI
    (`--screen WxH`, `--layout`, `--slots`, `--display gamescope|direct`, `--program`,
    `--program-arg`, `--device SLOT:CLASS:HOST[:SANDBOX]`, `--mask-hidraw`, `--duration-ms`,
    `--spawn-delay-ms`, `--grace-ms`, `--kill-ms`, `--wait-ms`, `--cancel-after-ms`, `--out`,
    `--enable-kwin`, `--dry-run`). Explicit `--program` receives only `--program-arg` values;
    default sibling `decksplit-slot-probe` receives generated panel/report arguments.
  - `src/bin/decksplit-slot-probe.rs`: harmless probe writing `slot-N-report.json` with configured
    panel rectangle, actual display dimensions via `xdpyinfo` when available, visible `/dev/input`
    and `/dev/hidraw*` node evidence, readability/errors and decoded synthetic evdev button
    signals.
  - `scripts/runtime_smoke.py`: reproducible local smoke/evidence script for two direct-bwrap slots,
    graceful cancellation and forced cleanup of a stubborn descendant.
  - Source modules split to stay under 500 lines (`plan.rs` 447, `supervisor.rs` 343,
    `process.rs` 237, `cli/options.rs` 249, `cli/mod.rs` 200, `validate.rs` 127, `error.rs` 71,
    `kwin.rs` 189, `cli/request.rs` 109, probe 398).
  - Runtime app integration remains deferred: `decksplit-app` Play is still clearly labeled fixture
    simulation; no Rune process spawn or game launch exists yet.
- **Tests executed (exact commands + results):**
  - `cargo fmt --all -- --check` → clean.
  - `cargo test --workspace --locked` → **93 passed**: app 7, core 17 unit + 5 `matching` + 20
    `state`, platform 6 unit + 5 `replay`, prism 16, runtime **17** (3 `process` unit tests;
    7 `tests/plan_contract.rs` PartyDeck command/env/device contract, geometry/KBM, direct-bwrap/
    pad filter, validation errors, sanitized summary, AppImage bwrap selection, KWin/Gaming Mode
    plans; 2 `tests/isolation.rs` direct-bwrap two-slot probe isolation and CLI two-slot/
    cancellation; 5 `tests/supervision.rs` failed slot isolation, timeout SIGTERM/reap, forced
    stubborn-descendant kill, unrelated-process safety, pre-spawn missing bwrap/stale device
    failure).
  - `cargo clippy --workspace --all-targets --locked -- -D warnings` → clean, no issues.
  - `cargo build -p decksplit-app --locked`, `cargo build -p decksplit-runtime --locked`,
    `cargo build --release --locked` → debug app/runtime and release builds succeeded.
  - `python3 scripts/runtime_smoke.py` → **PASS**: two direct-bwrap isolated probe slots, graceful
    cancellation, forced cleanup after grace timeout (stubborn descendant reaped);
    output `DeckSplit M4 local runtime smoke checks passed (direct-bwrap; gamescope/KWin pending)`.
  - `./target/debug/decksplit-runtime-cli --display gamescope --out target/tmp/m4-missing-gamescope`
    → exit code 2, `decksplit-runtime-cli: missing runtime dependency: gamescope`; output directory
    not created/allowed to mutate.
  - Headless regression preserved: `python3 scripts/headless/scenes.py` → **126/126 artifacts**;
    `python3 scripts/headless/run.py` → **83/83 scripted checks passed**.
  - Fixture/ref integrity: `fixtures/prism-root` digest
    `7c3db13a5f2d7f259526b3abaaf2e912d6c7f295e6de7a822d65275e08374cf4` and `fixtures/controllers`
    digest `6de17d0d23a6af2adf646098abe3ba77c5bf0d064149e2fd00441fe024c6e241` unchanged; `ref/`
    untouched.
- **Runtime isolation evidence (generated, gitignored under `artifacts/m4/final/`):**
  `runtime/manifest.json`, `runtime/slot-0-report.json`, `runtime/slot-1-report.json`,
  `runtime-isolation.json`, `runtime-cancel/manifest.json`, `runtime-forced/manifest.json` and
  per-slot/session logs. Local probe observed:
  - configured panels `slot-0 = 1280x400 at (0,0)` and `slot-1 = 1280x400 at (0,400)` in a
    `1280x800` top-bottom layout; actual host display reported via `xdpyinfo` as `4920x1920`
    (`DISPLAY=:0`) in explicit direct-bwrap mode (not nested Gamescope);
  - slot 0 sees only `/dev/input/event41` with decoded `button:South:pressed`; slot 1 sees only
    `/dev/input/event42` with decoded `button:East:pressed`; unassigned synthetic event node absent
    and `/dev/input/hidraw9` masked unreadable (`permission-denied`);
  - cancellation manifest `cancelled=true`, both slots `stopped_by_request=true` and no errors
    (exit by SIGTERM); forced manifest `timed_out=true`, both slots `forced=true`, and the stubborn
    descendant did not survive.
- **Actual hardware tests (or pending):** not performed for M4 hardware scope. Pending validation:
  real `gamescope` nested displays with configured panel geometry and `--backend=sdl`/
  `--display-index`; KWin DBus script loading and Desktop Mode split focus/return; Gaming Mode
  wrapper/shortcut focus and return; two real isolated controllers (Steam Deck built-in + external)
  seeing only assigned controller/hidraw masking with no input leak; real graceful/forced cleanup
  under Gamescope and no global permission/udev/system changes. No Minecraft/Java process was
  launched; no device grabs or global config/system changes were added.
- **Decisions/deviations:** Chose an explicit `DisplayBackend::DirectBwrap` host-test mode (no
  nested display; configured panel dimensions are metadata passed to the probe) because
  `gamescope` is absent, so real Gamescope panel validation is not claimed. Kept exact PartyDeck
  Gamescope/Bubblewrap argument/env/device-mask contract and KWin scripts verbatim; excluded
  Windows/Proton/UMU/Goldberg/Steam-runtime overlays. Supervised owned process groups rather than
  relying on `bwrap --die-with-parent`, since observed bwrap exits on SIGTERM while inner children
  can survive; timeout force-kills only owned groups and reaps bounded. Sanitized logs/manifests
  expose env keys only and never paths/values. KWin DBus/Gaming Mode commands are plan-only on the
  host and intentionally not executed.
- **Known flaws / limitations:** No real Gamescope nested-display panel-size verification; no KWin
  DBus/Gaming Mode focus/return execution; no physical Deck/controller hardware validation; runtime
  is not yet wired into the Rune app Play flow (M5 game launch still pending); `--display direct`
  is local test-only and not a substitute for the Gamescope production path. Bubblewrap mounts
  `--tmpfs /tmp`, so temporary paths used inside a slot must live outside `/tmp` (tests/smoke use
  `target/tmp`/`CARGO_TARGET_TMPDIR`). Upstream `ref/rune` workspace `hello` remains
  environment-blocked as recorded in M0.
- **Confirmation:** No Minecraft/Java launch, no `ref/` changes, no fixture mutations
  (digests verified), no device grabs, no permission changes, no system/global configuration changes
  and no global key injection. Runtime CLI only launches harmless probes or explicit test
  programs inside Bubblewrap; evidence is written only under requested/gitignored output paths.
  PartyDeck runtime/KWin provenance preserved in `THIRD_PARTY_NOTICES.md` and
  `crates/decksplit-runtime/assets/PROVENANCE.md`.
- **Next smallest task:** host-complete user review of M4; then run pending Gamescope/KWin and
  Steam Deck/controller hardware validation when hardware is available, and proceed to M5 legacy
  Prism backend bridge/first real Minecraft session only after the M4 exit gate is accepted.

## M5 — 2026-12-21 / maintained legacy bridge and isolated session preparation (partial: host-verified)

- **Status:** partial / host-verified. Implemented the maintained legacy backend copy and
  explicit-player bridge, Rune-independent session planning/coordinator CLI, source coordinator
  and app live Play preparation/cancel/return/failure flow. Host evidence uses temporary fixture
  roots, fake Prism/Java executables, synthetic evdev files and direct-bwrap slots. Real
  PrismLauncher accounts/fullscreen/Java process lock, real Minecraft launch/two-client gameplay,
  physical Steam Deck/controllers, Gamescope/KWin and Desktop/Gaming Mode focus/return remain
  pending hardware validation. Backend was committed separately as `10440c7`; M5 Rust/app/scripts
  and docs are committed in the M5 follow-up.
- **Implemented:**
  - Maintained backend copy under `backend/` (not `ref/`): legacy v0.4.3 files/tests kept intact
    (27 legacy tests), provenance/README added. Legacy `decksplit.py` remains a documented
    verbatim >500-line exception for old launch parity; new code is in `backend/bridge.py`
    (464 lines).
  - `backend/bridge.py`: explicit `list-packs --json`, `diagnose --json`, `prepare` and
    `launch-player` commands. Validates alias (non-Guest 3–16 ASCII alphanumeric/underscore),
    base ID, server and optional existing Prism account; uses legacy persistent
    `decksplit-<hash>` player IDs; registers base packs without PartyDeck handler/`.pd2`
    requirement; synchronizes mods/Controlify/fullscreen/runtime data roots; holds a per-player
    `flock` through preparation, Prism launch and actual Java exit; emits allowlisted schema-1
    JSON events on stdout with human/child logs on stderr; strips account/token/argv/env details
    from events and logs; returns child exit status or `128+signal` (errors exit 1, argparse 2).
  - `backend/BRIDGE-PROTOCOL.md` documents commands, events (`prepared`, `starting`,
    `child_started`, `exited`, `error`), exit codes, security/privacy boundaries and legacy fallback.
  - `crates/decksplit-runtime/src/session.rs` + `src/session_cli.rs` + `bin/decksplit-session-cli.rs`:
    pure session request/alias/server/account/device/layout validation and plan building over the
    existing M4 `RuntimePlan`; per-slot command
    `python3 <bridge> --root ... launch-player --base-id ... --player-alias ...` inside isolated
    slots; allowlisted schema-1 event parsing (`bridge_version` included; unexpected fields
    dropped); `decksplit-session-cli` coordinator (`--root`, `--base-id`, `--player
    ALIAS=HOST[:SANDBOX]`, `--bridge`, `--server`, `--account`, `--display
    gamescope|direct`, `--screen`, `--layout`, `--enable-kwin`, `--out`, cancellation/wait/grace/
    kill/spawn timing, `--dry-run`) reusing `SessionSupervisor` and writing sanitized evidence
    manifests/logs. Session CLI is 493 lines; session module 294 lines.
  - `crates/decksplit-app` live Play: new `session_runtime.rs`/`session_events.rs`/
    `session_worker.rs`/`modals/live_session.rs` plus `scenes_live.rs` synthetic previews. In
    `CatalogMode::Live`, Play builds explicit slots/devices from active players and latest
    controller snapshot, passes server override (including empty string for manual LAN), resolves
    bridge via `--bridge`/`DECKSPLIT_BRIDGE`/candidate paths, selects runtime display via
    `--runtime-display direct|gamescope`/`DECKSPLIT_RUNTIME_DISPLAY` (default Gamescope+KWin;
    direct disables KWin), validates via the shared runtime planner, spawns one owned worker,
    streams allowlisted events/warnings (Controlify absent warns but launches), logs to
    `<root>/v4-logs/decksplit-session`, supports Cancel/Escape stop of owned groups, auto-returns
    to lobby on success/cancel, and shows a failure screen with Return to lobby. Fixture/synthetic
    Play remains simulation-only. App crate now depends on path `decksplit-runtime` (`Cargo.lock`
    updated).
  - `scripts/session_smoke.py`: reproducible M5 coordinator smoke using a temp root, actual
    maintained bridge wrapper (patches only host desktop-Prism guard), fake Prism launching a
    fake `java` process, synthetic evdev files bound to slot-local `/dev/input/event41/42`,
    explicit aliases Kalle/Alina, no handlers/PartyDeck, no token leakage, distinct legacy player
    IDs and cancellation.
  - App/headless M5 coverage: synthetic scene previews `live-preparing`, `live-running`,
    `live-failed`; live headless cases `live_play_failure` (deterministic stale evdev node shows
    failure screen, error/log hint, Return to lobby focus, no simulated running/footer) and
    `live_play_dismiss` (Return to lobby logs clean dismissal and opens logs); copy/header/footer/
    about/settings/issues labels updated from M3/no-launch wording to M5 live Play wording while
    keeping fixture labels simulation-only. Module split restored `scenes.rs` to 575 lines (existing
    pre-M5 size) by moving live synthetic scenes to `scenes_live.rs` (83 lines); other new app
    modules are 388/265/195/294 lines and `session_events.rs` 265 lines.
- **Tests executed (exact commands + results):**
  - `cargo fmt --all -- --check` → clean.
  - `cargo test --workspace --locked` → **100 passed** (app 10 including 3 new session
    request/event/cancellation/failure tests; core 17 unit + 5 matching + 20 state; platform 6
    unit + 5 replay; prism 16; runtime 21 including 4 new `tests/session.rs` tests covering
    explicit-alias isolated two-slot bridge runs, validation/dry-run/plan edge cases, event/exit
    parsing, and cancellation; headless output summarized as 100 passed / 22 suites).
  - `cargo clippy --workspace --all-targets --locked -- -D warnings` → clean, no issues.
  - `cargo build --workspace --locked` and `cargo build --workspace --release --locked` →
    debug and release builds succeeded.
  - `cd backend && python3 -m unittest -v test_bridge test_v4 test_serverpack` → **36 tests OK**
    (9 new explicit-player bridge tests + 27 preserved legacy tests).
  - `python3 scripts/runtime_smoke.py` → **PASS**: M4 two-slot direct-bwrap isolation,
    cancellation and forced stubborn-descendant cleanup regression preserved.
  - `python3 scripts/session_smoke.py` → **PASS**:
    `PASS two-slot explicit-alias session (isolated devices, events, warnings)` and
    `PASS session cancellation (owned group stopped cleanly)`. Evidence confirms both slots exit 0
    with events `prepared → starting → child_started → exited`, Controlify warning propagated,
    Kalle only sees `/dev/input/event41` and Alina only `event42` (unassigned `event43` absent),
    fake Prism received `--offline/--profile Owner/--server 192.168.1.50:25565`, legacy state
    schema 4 has two distinct IDs, no `v4-handlers`/`PartyDeck` dirs, and `SECRET-TOKEN` absent
    from slot logs/manifest. Cancellation manifest has `cancelled=true`, slot
    `stopped_by_request=true`, signal 15, no error.
  - `python3 scripts/headless/scenes.py` → **135/135 scene artifacts rendered at scale 1** (44
    scenes × 3 sizes + default/four-players/left-right at 1920×1080), including new
    `live-preparing`, `live-running`, `live-failed` synthetic previews.
  - `python3 scripts/headless/run.py` → **88/88 scripted headless checks passed** (69
    fixture/synthetic + 19 live `--root`; includes 3 new synthetic live scene checks and 2 new
    live failure/dismiss cases). Repository fixture directories remained unchanged (headless
    before/after directory digest check passed; `git diff -- fixtures` clean); `ref/` untouched.
- **Screenshot/tree artifacts:** Generated (gitignored) under `artifacts/m3/final/`:
  - `artifacts/m3/final/scenes/screenshots/<scene>-<size>.png` and `trees/<scene>-<size>.json` +
    `scenes-manifest.json` (135, including `live-preparing-*`, `live-running-*`, `live-failed-*`).
  - `artifacts/m3/final/scripts/<case>-<size>.png` / `.json` + `manifest.json` (88; includes
    `live_play_failure-1280x800.*`, `live_play_dismiss-1280x800.*`, `live_preparing-800x600.*`,
    `live_running-1280x800.*`, `live_failed-1280x800.*`).
  - `artifacts/m5/final/session-two-slots/manifest.json`, `logs/slot-0.log`, `logs/slot-1.log`,
    `artifacts/m5/final/session-two-slots.json`, `artifacts/m5/final/session-cancel/manifest.json`,
    `logs/slot-0.log`, `artifacts/m5/final/session-cancel.json`.
- **Actual hardware tests (or pending):** not performed (no physical Steam Deck, real Prism
  accounts/packs, `gamescope` or physical controllers available). Pending: real PrismLauncher
  account selection/no chooser, real Minecraft Java launch and per-player Java lock through actual
  exit, two real clients joining LAN/remote server and playing, selected pack/player data
  persistence, fullscreen/Controlify on real packs, correct aliases and no cross-control under
  Gamescope/KWin on Steam Deck Desktop/Gaming Mode, and known-working v4 launch coexistence.
- **Decisions/deviations:** Kept legacy v0.4.3 files/tests as a maintained copy under `backend/`
  rather than editing `ref/`; added the new bridge as a separate module and documented the
  verbatim `decksplit.py` >500-line exception. Chose line-delimited allowlisted JSON events on
  stdout with human/child logs on stderr and no secrets; per-player `flock` is acquired and held
  through preparation/Prism/Java exit in `launch-player` so prepare/launch gaps cannot race.
  Session planning validates inputs before spawn and invokes the bridge inside each existing
  M4 isolated Bubblewrap slot. App live Play remains explicit about config (bridge path/display)
  and fixture/synthetic Play stays simulation-only. Host session tests/smoke patch
  `v.desktop_prism_closed` via a temporary wrapper because the host has an unrelated running
  desktop `prismlauncher`; the real bridge still enforces its desktop-Prism guard. No real
  Minecraft/Java launch was attempted on the host.
- **Known flaws / limitations:** No real Minecraft/account/Java/Prism hardware validation; no
  `gamescope` installed so production nested-display/KWin path is contract/plan-verified only;
  host has no real controller/Deck hardware; app live failure/dismiss is headless-tested with a
  deterministic stale evdev node, while live success/cancel paths are covered by runtime/session
  unit/integration tests and `scripts/session_smoke.py`, not by an app success headless script
  (no deterministic synthetic event-node mechanism in the app fixture path); `decksplit.py`
  remains above 500 lines as a preserved legacy parity exception; release build still lacks Rune
  headless tooling flags; upstream `ref/rune` workspace `hello` remains environment-blocked as
  recorded in M0.
- **Confirmation:** No real Minecraft/Java/Prism account launch, no physical device grabs, no
  permission or system/global config changes, no global key injection, no `ref/` changes and no
  repository fixture mutations. Host evidence writes only to gitignored `artifacts/` and temp
  directories. Legacy v4 launch path stays available independently.
- **Next smallest task:** review host-verified M5; when Steam Deck/Prism/Gamescope hardware is
  available run the pending M5 hardware validation (one slot then two, real accounts/fullscreen/
  server/two-client play, v4 coexistence), then proceed to M6 persistence/pack management.

## Post-M5 — 2026-12-21 / automatic latest Prism Launcher install (host-verified; hardware pending)

- **Status:** complete for the requested host-verifiable feature; partial overall until a real Steam
  Deck run validates first-start download/extraction and Prism's own first-run/account/Minecraft
  launch. Live mode with missing portable Prism executable checks official GitHub releases, downloads
  and verifies the latest stable x86-64 Linux Qt6 portable archive in a background worker, extracts
  it safely into `<root>/PrismLauncher`, shows progress/retryable failure and rescans on success.
  Deterministic/offline runs pass `--no-prism-install` (`DECKSPLIT_NO_PRISM_INSTALL=1`).
- **Implemented:**
  - `crates/decksplit-platform/src/sha256.rs`: streaming SHA-256 (`Sha256::update/finalize/
    finalize_hex`) exported from `lib.rs`; existing `sha256_hex` wraps it; added chunk-boundary test.
  - `crates/decksplit-prism/Cargo.toml`: uses existing `flate2 = "1"`, `tar = "0.4"`, `ureq = "3.5"`
    (locked `ureq 3.6.0` with rustls/aws-lc-rs/webpki-roots) and new path dep `decksplit-platform`.
  - `crates/decksplit-prism/src/release.rs` (411 lines, 4 tests): GitHub releases JSON model,
    strict stable tag validation (`v`/semver shape, rejects `999999`), unique Linux x86-64 Qt6
    portable `.tar.gz` asset selection (case-insensitive, rejects ambiguous assets, invalid/unsafe
    names, non-official download origins, missing sizes/digests); `InstallError` with explicit
    categories.
  - `crates/decksplit-prism/src/install.rs` (281 lines): `InstallPhase` (`CheckingRelease`,
    `Downloading{release,asset,downloaded,total}`, `Verifying`, `Extracting`), `prism_install_needed`
    (missing root/target/executable; rejects symlinked/malformed managed root or `PrismLauncher`),
    `install_latest_prism`/`install_prism_release`/`install_prism_archive`; ureq download streaming
    progress and hashing, verifies upstream size and optional `sha256:` digest, stages under managed
    root with stale staging cleanup.
  - `crates/decksplit-prism/src/archive.rs` (317 lines): validates every archive path/symlink target
    (no absolute/traversal/special files or escaping links), extracts via `tar::Entry::unpack_in`,
    chooses shallowest executable `PrismLauncher`/`prismlauncher`, rejects ambiguous layouts,
    atomically renames a fresh install into `<root>/PrismLauncher`, or safely merges skip-existing
    missing runtime files into an existing target so `instances/`, configs and custom files are
    preserved; refuses symlinked/malformed targets. `root.rs` exposes `PRISM_EXECUTABLES` crate-wide.
  - `crates/decksplit-prism/tests/install.rs` (414 lines): 5 passing integration tests + 1 ignored
    real-GitHub test covering fresh install, merge/preserve/`AlreadyInstalled`, ambiguous layout,
    malicious archive/traversal/symlink/special-file/target rejection, local HTTP progress/size/
    SHA-256 checks and live GitHub download/extract.
  - `crates/decksplit-app/src/catalog_install.rs` (438 lines incl. 3 unit tests): `PrismInstallState`
    (`Idle`, `Installing`, `Failed`), `PrismInstallDone`, event/inbox, waker, phase/progress labels,
    worker spawn, auto-start once when a live scan lacks `prism_exe`, manual `Install Prism`/`Retry
    install` action, stale-attempt ignoring and polling; fixture/synthetic retry logs simulation only
    without network/file I/O.
  - `crates/decksplit-app/src/catalog.rs` (338 lines): adds `CatalogStatus::Installing` and
    `InstallFailed(String)`, `CatalogUi.install`, install status titles/details/summary/headline/
    tone/blockers, progress label and install/retry action visibility (hidden when disabled or during
    install/ready states). `catalog_runtime.rs` (411 lines): install setup/waker, auto trigger after
    scans, preserves `Installing` across rescans and triggers rescan on success. `model.rs`/`main.rs`:
    live state enable flag, polls install worker, parses `--no-prism-install`/non-empty non-`0`
    `DECKSPLIT_NO_PRISM_INSTALL`, registers synthetic scenes; `session_runtime_tests.rs` updated
    `State::live` call.
  - App UI: `lobby_view/pack.rs` (426 lines), `modals/pack_picker.rs` (298), `modals/settings.rs`
    (424) show install progress and Install/Retry actions; `catalog.rs` helpers; `scenes_live.rs`
    (109) adds synthetic `catalog-installing` (Downloading 25.0/50.0 MiB) and
    `catalog-install-failed` (network unavailable) previews; `scenes.rs` unchanged 575-line existing
    exception.
  - Headless scripts: new `scripts/headless/catalog_install_retry.json`; `live_cases.py` passes
    `--no-prism-install` to all 19 live cases and asserts missing root hides `pack.install_prism`;
    `run.py`/`scenes.py`/`verify_scenes.py` cover the 2 new scenes (6 scene artifacts) and 4 new
    synthetic script checks (install progress/disabled Play/Refresh retained/hidden install action,
    failure reason/Retry/action log/Play blocked).
  - Documentation: `README.md`, `docs/BUILD.md`, `docs/06-IMPLEMENTATION-PLAN.md`,
    `THIRD_PARTY_NOTICES.md` (runtime-downloader crate licenses and Prism non-bundled notice) updated;
    feature files stay under 500 lines.
- **Tests executed (exact commands + results):**
  - `cargo fmt --all -- --check` → clean.
  - `cargo test --workspace --locked` → **113 passed, 1 ignored** (23 suites): app 13 (incl. 3
    install state/worker tests), core 42 (17 unit + 5 matching + 20 state), platform 12 (7 unit incl.
    streaming SHA-256 chunk boundary + 5 replay), prism 25 passed + 1 ignored (4 release parser, 7
    catalog, 6 preferences, 3 root, 5 install integration), runtime 21.
  - `cargo test -p decksplit-prism --test install installs_latest_prism_from_github -- --ignored --exact`
    → **1 passed** (run twice earlier; latest observed GitHub release 12.0.0, archive 54,091,075
    bytes, SHA-256 `2a3e849fa41c1b19721c13d8b9a4058eb883ba75bcd8986982811fbb5b4390bb`, extracted into
    temp root and cleaned).
  - `cargo clippy --workspace --all-targets --locked -- -D warnings` → clean, no issues.
  - `cargo build --workspace --locked` and `cargo build --workspace --release --locked` → succeeded.
  - `cd backend && python3 -m unittest -v test_bridge test_v4 test_serverpack` → **36 tests OK**.
  - `python3 scripts/runtime_smoke.py` → **PASS** (two direct-bwrap slots, cancellation, forced
    cleanup).
  - `python3 scripts/session_smoke.py` → **PASS** (two-slot explicit-alias session and cancellation).
  - `python3 scripts/headless/run.py` → **92/92 scripted headless checks passed** (73
    fixture/synthetic + 19 live `--no-prism-install`).
  - `python3 scripts/headless/scenes.py` → **141/141 scene artifacts rendered at scale 1** (46
    scenes; includes `catalog-installing-*`, `catalog-install-failed-*`).
  - Manual live missing-root headless smoke: `./target/debug/decksplit-app --root
    /tmp/opencode/decksplit-auto-root --controllers-fixture fixtures/controllers/m3-live.json
    --runtime-display direct --size 1280x800 --scale 1 --tree /tmp/opencode/auto-tree.json --at
    mark:end --realtime --script /tmp/opencode/auto-wait.json` (8s mark, no `--no-prism-install`) →
    exit 0; downloaded/extracted real Prism 12.0.0 into
    `/tmp/opencode/decksplit-auto-root/PrismLauncher/PrismLauncher` (mode 0755); catalog rescanned to
    `MissingInstances` naming `<root>/PrismLauncher/instances`; no `.decksplit-prism-install-*`
    staging directory remained; temp root/tree/script removed afterward.
  - `git diff -- fixtures` clean and before/after fixture digest check passed; `ref/rune` clean at
    `711cf8162f4dd167c7c3a6d05b51ddc24c245e5d`; `ref/partydeck` clean at
    `f5168d47f6254d04127fbbcc4d5fd385e44bf24b`.
- **Screenshot/tree artifacts:** generated (gitignored) under `artifacts/m3/final/` including new
  scene PNG/tree pairs for `catalog-installing-{1280x800,1280x720,800x600}` and
  `catalog-install-failed-*`, plus scripted outputs
  `catalog_installing_progress-{1280x800,800x600}.*` and
  `catalog_install_failed_retry-{1280x800,800x600}.*`; updated manifests 141 scene artifacts and 92
  scripted checks.
- **Actual hardware tests (or pending):** not performed (no physical Steam Deck/hardware or real
  Prism account available). Pending: first-start network install and binary launch on Steam Deck,
  Prism first-run instance creation/account chooser, real Minecraft launch after auto-install, and
  update/repair behavior against a real existing PrismLauncher folder while Prism is not running.
- **Decisions/deviations:** Install target is existing managed `<root>/PrismLauncher` (matching
  catalog/bridge expectations). Prism is never bundled/redistributed; only official GitHub release
  asset URLs selected by the strict parser are accepted. Verification uses advertised asset size and
  optional upstream `sha256:` metadata while streaming progress. Existing target without executable
  is merged skip-existing to preserve user files; existing valid executable is never overwritten
  (`AlreadyInstalled`). Auto-install attempts once per app session, leaving failures retryable rather
  than looping; `--no-prism-install`/`DECKSPLIT_NO_PRISM_INSTALL` disables both auto and manual
  actions. Added `ureq`/rustls/flate2/tar deps rather than shelling out to curl/tar, keeping safe
  path/symlink validation in Rust; no framework switch. Headless live cases explicitly disable
  installer to avoid network/missing-root side effects.
- **Known flaws / limitations:** Prism first-run/account/Minecraft launch after install remains
  unverified on hardware; offline/upstream GitHub API or asset-layout changes produce a retryable
  install failure; SHA-256 verification is best-effort when upstream release metadata omits a digest
  (size is always checked); no user-facing cancel of an in-flight background install (progress and
  retry failure are shown); headless synthetic retry does not exercise the live worker; real Steam
  Deck/Prism/Gamescope/Minecraft validation from M5 remains pending.
- **Confirmation:** No Prism binary bundled/redistributed; no real Minecraft/Java launch, no physical
  device grabs, no permission/system/global config changes, no global key injection, no `ref/`
  changes and no fixture mutations. Untracked local `prism/` directory is unrelated existing user
  work and was neither modified nor staged. Network access was limited to official GitHub release
  lookup/download in the ignored test and temporary-root live smoke; all deterministic tests disable
  the installer.
- **Next smallest task:** review host-verified automatic Prism install; validate first-start
  download/extraction and real Prism/Minecraft launch on Steam Deck when hardware is available, then
  proceed to M6 persistence/advanced pack management.

## Post-M5 follow-up — 2026-12-21 / portable default root and ignore Prism temp dirs

- **Status:** complete for host-verifiable behavior; hardware validation from post-M5/M5 remains
  pending. Native app default managed root moved next to the application executable
  (`<executable dir>/partydeck-minecraft`); hidden/temp instance folders such as Prism's `.tmp`
  are ignored silently instead of producing `invalid skipped`/catalog warnings.
- **Implemented:**
  - `decksplit-prism::resolve_root` / `root_from_env` now resolve default root from
    `std::env::current_exe()` parent directory, still overridden by `DECKSPLIT_ROOT`/`--root`; bare
    or unavailable executable paths fall back to `./partydeck-minecraft`. App source label is
    `default next to executable`; existing home roots remain usable via explicit override. Legacy
    v0.4.3 backend direct default remains `~/partydeck-minecraft` for compatibility.
  - Catalog scanner skips dot-prefixed instance directory entries (`.tmp`, other Prism internal
    hidden temp folders) before validation/reporting, so they are not counted as invalid skipped
    or listed as issues; malformed real instances like `invalid-json` still report as before.
  - Updated root/catalog tests, synthetic preview root paths/labels and headless scene checks;
    updated README, BUILD, product/root docs, implementation plan and progress docs.
- **Tests executed (exact commands + results):**
  - `cargo fmt --all -- --check` → clean.
  - `cargo test --workspace --locked` → **113 passed, 1 ignored** (23 suites), including updated
    root resolution tests (executable-adjacent default, explicit override precedence, fallbacks)
    and catalog test proving `.tmp`/`.hidden-temp` are ignored without issues while invalid
    instances still report.
  - `cargo clippy --workspace --all-targets --locked -- -D warnings` → clean.
  - `python3 scripts/headless/run.py` → **92/92 scripted headless checks passed**;
    `python3 scripts/headless/scenes.py` → **141/141 scene artifacts rendered at scale 1** (updated
    synthetic catalog root paths/labels verified).
  - Manual copied-binary live headless check (`/tmp/opencode/decksplit-root-check/decksplit-app`
    with `--no-prism-install`, no `--root`) showed root
    `/tmp/opencode/decksplit-root-check/partydeck-minecraft` with source
    `default next to executable`, left no root directory created, and cleaned temp files.
- **Actual hardware tests (or pending):** unchanged/pending: Steam Deck first-start install,
  real Prism account/first-run/Minecraft launch and Gamescope/KWin/controller hardware validation.
- **Decisions/deviations:** Kept folder name `partydeck-minecraft` and placed it as a sibling folder
  next to the app executable rather than using the executable directory itself, preserving managed
  data containment and existing layout contract. Did not auto-fallback to the old home root because
  the requested default behavior is executable-adjacent; users with existing data pass `--root
  ~/partydeck-minecraft` or `DECKSPLIT_ROOT`. Ignored all dot-prefixed instance directories, not
  just the literal `.tmp`, matching Prism internal temp/hidden folder behavior.
- **Known flaws / limitations:** If the executable lives in a read-only location, default installer
  creation next to it will fail with a retryable error; use `--root`/`DECKSPLIT_ROOT` in that case.
  No hardware validation yet.
- **Confirmation:** No real Minecraft/Java launch, no device grabs, no permission/system/global
  config changes, no `ref/` changes and no repository fixture mutations. Untracked local `prism/`
  user directory left untouched.
- **Next smallest task:** review these adjustments; validate on Steam Deck when hardware is
  available, then proceed to M6.

## Post-M5 follow-up — 2026-12-21 / fix Linux sysfs controller bitmap parsing

- **Status:** complete for the host-verified bug fix; physical capture/navigation still needs a
  button press on real hardware for final confirmation.
- **Bug / root cause:** Linux sysfs `capabilities/key` prints bitmap words highest-word first
  (for example an Xbox Wireless Controller shows `7cdb000000000000 0 0 0 0`, where `BTN_SOUTH`
  lives in the first printed word). `decksplit-platform::bitmap_contains` indexed words from the
  start as if least-significant-word-first, so real host controllers failed gamepad
  classification (`BTN_SOUTH` lookup read word 4 = 0) and were silently skipped as non-gamepad
  groups. Replay fixtures had encoded the same reversed assumption, hiding the bug in tests. The
  host Settings card currently showed `0 connected ... 12 issue(s)` with no Xbox controller.
- **Implemented:**
  - `crates/decksplit-platform/src/sysfs.rs`: `bitmap_contains` now iterates words in reverse
    (`split_whitespace().rev().nth(word_index)`), matching real Linux sysfs output; tests now use
    real Xbox/keyboard bitmap lines (`BTN_SOUTH/BTN_EAST/BTN_START/BTN_MODE`, `KEY_SPACE/KEY_A/
    KEY_ESC`, `KEY_POWER/KEY_WAKEUP`) and assert the fixture gamepad bitmap in real word order.
  - `crates/decksplit-platform/src/fingerprint.rs`: ordinary non-gamepad input groups (audio
    jacks, power buttons, etc.) are skipped silently instead of emitting noisy
    `Ignored non-gamepad input group at ...` discovery issues; regression test includes an
    audio-jack group and asserts no issues.
- **Tests executed (exact commands + results):**
  - Before fix: host live headless Settings check with temp root and no controller fixture showed
    `0 connected · 0 remembered · 0 ignored virtual · 12 issue(s)` and no controller item.
  - `cargo fmt --all -- --check` → clean; `cargo clippy --workspace --all-targets --locked -- -D
    warnings` → clean; `cargo test --workspace --locked` → **113 passed, 1 ignored**.
  - After fix: same host live headless Settings check showed
    `1 connected · 0 remembered · 0 ignored virtual · 0 issue(s)` and controller item
    `event24 | Xbox Wireless Controller — Bluetooth identity` from real `/sys` discovery; no
    read-only input-open note/issues (event24 readable with udev ACL).
- **Actual hardware tests (or pending):** host Xbox controller discovery verified; actual button
  capture/app navigation and Steam Deck/gameplay controller isolation remain pending user/hardware
  validation.
- **Decisions/deviations:** Fixed the parser to match kernel bitmap output and updated the test
  fixture instead of special-casing Xbox; removed meaningless ignored-interface warnings for
  ordinary non-gamepad input groups. No controller grabs or global input changes.
- **Known flaws / limitations:** Controller event read still needs `/dev/input/event*` permission
  (udev ACL/input group); without it discovery still lists the controller but logs input
  monitoring unavailable and capture/navigation cannot work. Real hardware validation remains
  pending.
- **Confirmation:** No real Minecraft/Java launch, no device grabs, no permission/system/global
  config changes, no `ref/` changes, no fixture mutations; temp roots removed. Untracked `prism/`
  left untouched.
- **Next smallest task:** user retest controller capture/navigation with the connected Xbox pad;
  then validate remaining Steam Deck/Gamescope/Prism hardware gaps.

## Post-M5 follow-up — 2026-12-21 / Start quick-connect, focus gating, Gamescope fallback, Controlify metadata, `data` default root

- **Status:** complete for host-verifiable behavior; physical Steam Deck/Xbox/Prism/Minecraft
  hardware validation remains pending.
- **Implemented:**
  - **Controlify detection by mod metadata:** `decksplit-prism` now scans enabled top-level
    `*.jar` files under `minecraft/mods` and matches exact `controlify` mod IDs in
    `fabric.mod.json`, `quilt.mod.json`, `META-INF/mods.toml` / `META-INF/neoforge.mods.toml`
    (`[[mods]]` tables and modern inline `mods = [{...}]` arrays). Filenames are never trusted;
    disabled JARs/symlinks/add-on IDs are ignored. Readable mods without Controlify reports absent;
    missing/unreadable mods stays unknown. The maintained legacy Python backend detection also
    recognizes inline NeoForge `mods = [...]` metadata. Verified `Some(true)` on the local real
    `controlify-4.1.0-mc26.4-universal.jar` in the existing managed Fabulously Optimized instance.
  - **Start quick-connect:** pure core `LobbyState::quick_assign_first_available` assigns a
    connected, currently unowned controller to the first player in player order with
    Unassigned/Disconnected status, persists remembered bindings, keeps identity-less assignments
    session-only, and never steals an already assigned controller. The app triggers it only on a
    new Start press in the idle root lobby (no overlay, session or suppressed capture button),
    logs/announces the assignment, and leaves assignment-capture modals/modals/sessions in control.
  - **Window focus gating:** Rune `.on_focus` callback updates state; blur resets nav/repeat and
    queued input and ignores controller events while snapshots continue to update; focus resumes
    input. Controller footer hint now includes `Start assign`.
  - **Gamescope fallback:** default/automatic Play resolves to Gamescope+KWin when `gamescope` is
    available and otherwise falls back to direct Bubblewrap without KWin with a logged/announced
    warning. Explicit `--runtime-display gamescope` or env `gamescope` stays strict and preserves
    the missing-dependency error; `direct` remains explicit direct-bwrap.
  - **Default root rename/migration:** default managed root is now `<executable dir>/data`
    (fallback `./data`). On startup without explicit `--root`/`DECKSPLIT_ROOT`, an existing real
    `<executable dir>/partydeck-minecraft` directory is renamed to `data` when `data` is absent,
    preserving files byte-for-byte; existing `data` wins, symlinks are never followed, explicit
    overrides are untouched, and rename failure falls back in place. Synthetic preview paths and
    headless scene checks use `/home/deck/DeckSplit/data`. Existing `target/debug/partydeck-minecraft`
    was migrated to `target/debug/data` and its Prism instance, v4 state and Kalle/Alina native
    preferences remained intact.
- **Tests executed (exact commands + results):**
  - `cargo fmt --all -- --check` → clean.
  - `cargo clippy --workspace --all-targets --locked -- -D warnings` → clean, no issues.
  - `cargo test --workspace --locked` → **121 passed, 1 ignored** (24 suites), including new
    Controlify metadata tests (Fabric/Quilt/Forge table/NeoForge inline/disabled/add-on/missing
    mods), core quick-assign/never-steal tests, app Start quick-connect/capture-precedence/focus
    tests, Gamescope fallback/strict tests, and root migration/no-overwrite/symlink tests.
  - `cd backend && python3 -m unittest -v test_bridge test_v4 test_serverpack` → **36 tests OK**,
    including inline NeoForge `mods = [...]` positive and dependency-negative cases in `test_v4`.
  - `python3 scripts/headless/run.py` → **92/92 scripted headless checks passed** (73
    fixture/synthetic + 19 live `--no-prism-install`) against the rebuilt app.
  - Temporary integration check called `scan_catalog(target/debug/data)` → Fabulously Optimized
    `controlify = Some(true)`; temporary test file removed afterward.
  - `python3 scripts/headless/scenes.py` → **141/141 scene artifacts rendered at scale 1** after
    the synthetic path updates.
- **Actual hardware tests (or pending):** not performed (no physical Steam Deck/controller/Minecraft
  hardware available here). Pending: real controller Start quick-connect, unfocused/focused window
  input behavior, real Gamescope vs fallback launch on Steam Deck, and real Play Minecraft with the
  existing Prism root.
- **Decisions/deviations:** Start assigns connected unowned controllers only to existing players
  (no new player creation), chooses Unassigned/Disconnected in player order, and treats modal/capture
  states as higher priority; window focus gating applies to controller input only (keyboard/mouse
  unchanged); Gamescope fallback is limited to automatic/default display selection; legacy root is
  only renamed by same-directory `rename` and never copied/overwritten; explicit overrides are never
  migrated.
- **Known flaws / limitations:** Root migration requires write permission on the executable's parent
  directory; if rename fails the app keeps using the legacy folder in place with a warning. Start
  quick-connect, focus gating and focus callback invocation still need verification with physical
  controller input on hardware. Controlify detection covers enabled top-level JAR metadata only;
  nested/unsupported metadata may report absent/unknown.
- **Confirmation:** No real Minecraft/Java launch, no device grabs, no permission/system/global
  config changes, no `ref/` changes and no repository fixture mutations; untracked `prism/` left
  untouched.
- **Next smallest task:** review and retest on the host: Start quick-assign, unfocused window input,
  and Play Minecraft with the existing migrated `target/debug/data` root; then hardware validation.

## Post-M5 follow-up — 2026-12-21 / automatic catalog watcher and lobby status cleanup

- **Status:** complete for host-verifiable behavior; physical Steam Deck/Prism/Minecraft hardware
  validation remains pending.
- **Bug / root cause:** the live lobby rendered a second catalog status section below the pack
  strip (summary, root/source, preferences, stale/issues, install progress, Refresh), duplicating
  catalog details already available in the pack picker, Settings and readiness Details. Catalog
  changes also required tapping Refresh or controller X.
- **Implemented:**
  - **Metadata-only catalog watcher:** new `decksplit-prism::catalog_watch_signature(root)`
    (`crates/decksplit-prism/src/watch.rs`) hashes metadata for root/Prism/instances folders,
    `instance.cfg`, `mmc-pack.json`, `minecraft/mods` jar entries, icons, Prism executable
    candidates and legacy `decksplit-v4.json`. Missing paths are part of the signature; hidden
    temp folders such as Prism's `.tmp` and unmonitored directory mtime/ctime changes are ignored
    so unrelated log/preference writes do not trigger rescans.
  - **Automatic rescan loop:** `CatalogUi` tracks the last applied watch signature and a 750 ms
    keyed Rune wake (`WakeKey`/`tx.wake_at_key`). `poll_catalog` checks the signature only when
    due, skips while a scan or Prism install is already running, and requests a scan only when the
    signature changes. `CatalogMessage` carries the signature captured before scanning so
    stale-token messages never update the baseline; changes occurring during a scan are detected
    on the next poll.
  - **Lobby cleanup:** removed the entire lobby catalog status row (`catalog-status`, summary,
    root, preferences, stale/issues/install progress, `pack.refresh`) from
    `lobby_view/pack.rs`. `Install Prism`/`Retry install` remains in the pack strip when needed;
    pack subtitle continues to show loading/error/install progress when no pack is selected.
  - **Refresh buttons removed:** pack picker and Settings no longer render Refresh buttons; their
    empty/blocker wording now says DeckSplit rescans automatically. Catalog details remain in the
    pack picker/Settings/readiness Details. Controller X keeps the internal manual rescan action
    as an optional fallback.
  - **Tests/scripts:** added prism watch signature tests (creation, rename, mods jar, legacy v4,
    icon, removal, hidden `.tmp` ignored); runtime stale-message test now verifies watch baseline
    is updated only by current messages. Live `m2_live_refresh` no longer taps Refresh; it edits
    Prism at 0.6 s and verifies the watcher discovers the new base pack before opening the picker.
    Synthetic/live headless checks assert lobby status keys and all visible Refresh buttons are
    absent, while Retry install/pack-strip progress still work.
- **Tests executed (exact commands + results):**
  - `cargo fmt --all -- --check` → clean.
  - `cargo clippy --workspace --all-targets --locked -- -D warnings` → clean, no issues.
  - `cargo test --workspace --locked` → **122 passed, 1 ignored** (25 suites), including the new
    prism watcher signature test.
  - `cd backend && python3 -m unittest -q test_bridge test_v4 test_serverpack` → **36 tests OK**
    (unchanged backend; rerun clean).
  - `python3 scripts/headless/run.py` → **92/92 scripted headless checks passed** (73
    fixture/synthetic + 19 live `--no-prism-install`), including automatic watcher live refresh.
  - `python3 scripts/headless/scenes.py` → **141/141 scene artifacts rendered at scale 1**.
- **Actual hardware tests (or pending):** not performed; automatic rescan with real Prism Launcher
  creating/removing instances or mods on Steam Deck still needs hardware confirmation.
- **Decisions/deviations:** chose lightweight metadata polling instead of OS inotify to stay
  portable/dependency-free and use Rune's keyed wake timer; a 750 ms scan cadence balances
  responsiveness and I/O. Visible Refresh buttons were removed while controller X rescan remains
  an internal fallback. Settings/pack picker retain catalog details (root/summary/prefs) even
  though the lobby section is gone.
- **Known flaws / limitations:** signature uses file metadata (size/mtime/ctime/inode) rather than
  content hashes; same-metadata in-place content changes could be missed, and heavily populated
  mods directories cost metadata reads every 750 ms. Scans triggered during an active scan/install
  are deferred to the next timed poll. Controller X manual rescan remains undocumented in visible
  buttons but is listed in the footer hint.
- **Confirmation:** No real Minecraft/Java launch, no device grabs, no permission/system/global
  config changes, no `ref/` changes and no repository fixture mutations; untracked `prism/` left
  untouched.
- **Next smallest task:** review the cleaned lobby and watcher behavior, then validate automatic
  rescan plus existing controller/Prism/session flows on the Steam Deck.

## Post-M5 follow-up — 2026-12-21 / self-heal duplicate v4-runtime shared directories

- **Status:** complete for host-verified backend behavior and deployed to the Steam Deck; physical
  gameplay confirmation remains pending.
- **Bug / root cause:** on the Steam Deck, Kalle's `v4-runtime/.../decksplit-.../java` became a real
  directory containing the downloaded `java-runtime-epsilon` tree while canonical
  `PrismLauncher/java` also held the same tree. On the next launch, `decksplit4.runtime()` treated
  any existing non-symlink target as fatal (`Unexpected runtime directory .../java`). This can
  happen when Prism downloads/runs Java on first launch before the shared source exists or after a
  player runtime has already materialized its own copy.
- **Implemented:**
  - `backend/decksplit4.py` `runtime()` now self-heals existing real `libraries`, `assets` and
    `java` directories: if canonical source is absent it renames the runtime directory into
    canonical Prism; if canonical source exists it compares the trees first, fails without
    modifying anything on conflicting files/symlinks, then merges missing entries, removes only
    verified identical duplicates, and creates the shared symlink. Missing canonical shared
    directories are created so subsequent launches always link through canonical rather than
    materializing another private copy. Symlinked sources/targets are checked for unexpected
    links.
  - Added backend regression tests for duplicate Java directory healing/preservation, missing
    canonical shared directory creation and conflict rejection with no overwrite.
  - Deployed updated backend/app to the Deck via the local ignored deploy helper (existing
    `data/` untouched by the sync).
- **Tests executed (exact commands + results):**
  - `cd backend && python3 -m unittest -v test_bridge test_v4 test_serverpack` → **38 tests OK**
    (including 2 new runtime self-heal/conflict tests; existing legacy launch/runtime tests pass).
  - `python3 -m py_compile backend/decksplit4.py backend/bridge.py` → clean.
- **Actual hardware tests (or pending):** launch retried on Deck after deploy; full Minecraft
  startup/split-screen play still needs user confirmation.
- **Decisions/deviations:** preserved canonical copy on conflict instead of overwriting or deleting
  unknown files; only byte-identical duplicates are removed; runtime shared directories are
  Prism-managed caches (no user saves/configs touched).
- **Known flaws / limitations:** comparing large duplicate trees happens once on self-heal and can
  take a moment; genuinely conflicting duplicate trees still fail with an actionable error naming
  the conflicting path and leave both trees untouched.
- **Confirmation:** No real Minecraft/Java launch, no device grabs, no permission/system/global
  config changes, no `ref/` changes and no repository fixture mutations; untracked `prism/` left
  untouched.
- **Next smallest task:** retry Play Minecraft on the Deck and confirm automatic runtime healing
  lets both slots start.

## Post-M5 follow-up — 2026-12-21 / real Prism icons, fullscreen defaults, unstarted detection and `.mrpack` export

- **Status:** implemented and host-verified; deployment and real Steam Deck confirmation pending.
- **Implemented:**
  - **Real Prism icons:** `decksplit-prism` now loads Prism `iconKey` icons in WebP in addition to
    PNG/JPEG/SVG (magic validation accepts RIFF/WEBP; Rune image loading supports WebP), so modpack
    tiles show the actual Prism icon and keep the initial-letter fallback only when no safe icon is
    available.
  - **Fullscreen for every instance:** `backend/decksplit4.py` `configure_all_fullscreen(root)`
    applies Minecraft fullscreen to every safe instance directory (`fullscreen:true`, plus
    `exclusiveFullscreen:true` on modern Minecraft unless `DECKSPLIT_FULLSCREEN_MODE=borderless`).
    Called from legacy `enable`/`launch`, bridge `prepare`, new bridge `ensure-fullscreen`, and a
    one-time app `bridge_sync` after the first live scan. Symlinks/hidden directories are skipped.
  - **Unstarted base detection:** `instance.cfg` positive launch markers or a regular log file under
    `minecraft/logs`/`.minecraft/logs` mark a pack started; options/config files alone do not.
    Unstarted base packs stay listed (picker explains "Not started — launch once in Prism Launcher")
    and add a core readiness blocker that disables Play and shows the error beside readiness.
  - **`.mrpack` export:** new `backend/mrpack.py` and bridge `export-mrpack --base-id ID [--output
    PATH]` export an unmodified base pack atomically: matching Prism cached original (`prism-cache`),
    otherwise rebuild from `mrpack/modrinth.index.json` + filtered overrides (`rebuilt`), otherwise
    synthesize from `mmc-pack.json` + `mods/.index/*.pw.toml` (`generated`). Default output
    `<root>/exports/<name>-<version>.mrpack`; unsafe/symlink paths and generated bases are rejected.
    App `pack_export.rs` runs a background worker and pack picker exposes `Export .mrpack` with
    progress/success/error status; fixture/synthetic previews only log simulation.
  - **UI polish:** centered the connection server-address text input content/placeholder
    horizontally and vertically, and removed the live-mode "Live Prism" chip from the app header
    (fixture preview retains its fixture-mode chip). Headless checks assert centered input bounds
    and no live status chip.
  - **Fixtures/tests:** added `not-started-base` and launch markers to started fixtures; updated
    `live_refresh` expectation to 6 base packs; added `live_unstarted`, `live_export`,
    `catalog_export_preview`, `backend/test_mrpack.py`, prism started/icon tests and core blocker
    tests. Updated bridge protocol/README/BUILD docs and fixture README.
- **Tests executed:**
  - `cargo fmt --all -- --check` → clean.
  - `cargo test --workspace` → all workspace tests pass (including new prism started/WebP and core
    unstarted blocker tests).
  - `cd backend && python3 -m unittest -q test_v4 test_serverpack test_bridge test_mrpack` → **45
    tests OK**.
  - `python3 scripts/headless/run.py` → **95/95 scripted headless checks passed**.
- **Hardware validation pending:** confirm real WebP icons render on Deck, every existing base/player
  instance gets fullscreen options, unstarted base disables Play with visible error, and binary
  export file opens/imports in Prism/Modrinth.

## Post-M5 follow-up — 2026-12-22 / fullscreen options preserved through Minecraft resets and modpack defaults

- **Status:** implemented and host-verified; Steam Deck reachable deployment/hardware confirmation pending.
- **Cause/fix:** fullscreen settings alone were not enough when options lacked a valid data
  `version:`, a modpack Config Manager default-options file was present, or Minecraft had saved
  `startedCleanly:false` from an interrupted previous startup (Minecraft resets fullscreen on next
  start). New `backend/fullscreen.py` (used by `configure_fullscreen`/`configure_all_fullscreen`)
  preserves existing valid options, seeds missing/two-line stub options from
  `config/modpack_defaults/options.txt`, discovers a missing data version from a same-version sibling
  or Prism client jar, writes `fullscreen:true` + modern `exclusiveFullscreen:true` (or borderless),
  sets `startedCleanly:true`, and updates matching modpack defaults. Symlinks are rejected/skipped.
- **Tests:** added `backend/test_fullscreen.py` (preserve/repair/seed/jar-version/borderless/symlink)
  and updated `test_v4.py` expectations; `cd backend && python3 -m unittest -q test_v4
  test_serverpack test_bridge test_mrpack test_fullscreen` → **51 tests OK**.
- **Pending:** Deck (`gabeboy`) was offline (last seen 12h) so deploy and inspection of the manually
  configured instance could not run; deploy and verify all instances launch fullscreen when online.

## Post-M5 follow-up — 2026-12-29 / Gaming Mode nested KWin session

- **Status:** implemented, host-verified and deployed to the Steam Deck; real Play-button gameplay
  validation in Gaming Mode remains pending.
- **Bug / root cause:** SteamOS Gaming Mode runs under Gamescope without an `org.kde.KWin` DBus
  service, so loading the split-screen KWin script failed with `KWin startup failed: KWin DBus
  command qdbus6: exited with exit status: 1` (`Cannot find 'org.kde.kwin.Scripting.loadScript' ...
  Service 'org.kde.KWin' does not exist`).
- **Implemented:**
  - New `crates/decksplit-app/src/kwin_session.rs` runs at startup before the app initializes:
    when `XDG_CURRENT_DESKTOP` includes `gamescope` (or `--kwin` is passed), it is not already
    nested (`DECKSPLIT_KWIN_NESTED=1`), not using direct runtime display, and `kwin_wayland` is
    available, it re-execs via `CommandExt::exec` into `kwin_wayland --xwayland --width 1280
    --height 800 --exit-with-session <inner app>`. Using `exec` keeps the service/shortcut process
    alive as `kwin_wayland` instead of orphaning it when the outer wrapper exits.
  - `crates/decksplit-runtime/src/kwin.rs` `gaming_mode_plan` now shell-escapes inner arguments,
    injects `DECKSPLIT_KWIN_NESTED=1`, and keeps the shared 1280x800 Gaming Mode plan.
  - `crates/decksplit-runtime/tests/plan_contract.rs` covers nested marker/env and quoting.
  - Local-only ignored deploy helper now detects Gaming Mode and only syncs/updates the executable
    (does not auto-start or treat the intentionally nested launch as a failure); desktop mode still
    launches normally.
- **Tests executed:**
  - `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`,
    `cargo test --workspace --locked` → **128 passed, 1 ignored**.
  - `cd backend && python3 -m unittest -q test_v4 test_serverpack test_bridge test_mrpack
    test_fullscreen` → **51 tests OK**.
  - `python3 scripts/headless/run.py` → **95/95 scripted headless checks passed**.
  - `python3 scripts/headless/scenes.py` → **141/141 scene artifacts rendered at scale 1**.
- **Deck validation so far:** updated executable/backend deployed to
  `/home/deck/Applications/DeckSplit`; manual Gaming Mode launch confirmed `kwin_wayland` nested
  under Gamescope starts the inner app, exposes `org.kde.KWin /Scripting`, and successfully
  load/start/unloads `splitscreen_kwin_vertical.js` over `qdbus6`. Deploy helper now reports
  `Gaming Mode detected; executable updated. Start DeckSplit from its Steam shortcut.` without
  launching.
- **Pending:** launch the Steam shortcut, press Play Minecraft in Gaming Mode, and confirm both
  slots launch fullscreen within the nested KWin session (`data/v4-logs/decksplit-session/`).
- **Confirmation:** No real Minecraft/Java launch or device grabs in host tests; no system/global
  config changes and no `ref/` changes.
