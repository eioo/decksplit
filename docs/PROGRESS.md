# DeckSplit native — progress

Hardware tests are only marked complete when run on actual Steam Deck hardware. M1 is fixture-only
and does not validate real Minecraft, Prism, Gamescope, controller isolation or accounts.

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
