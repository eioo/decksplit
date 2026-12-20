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
