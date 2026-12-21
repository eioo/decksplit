# Incremental implementation plan

**Execution discipline:** one milestone per reviewable change. Begin each with reading corresponding docs and local code; conclude with tests, observed limitations and `docs/PROGRESS.md` update. Do not mark hardware tests complete unless run on hardware. Commit coherent small changes, never modify ref/ clones as application source. Each milestone must remain buildable; previous working v4 setup remains untouched.

Stages can be reordered only with explicit rationale. M0/M1 are the initial request to the coding agent. M2/M3 can be parallel conceptually, but finish both before real runtime. Every risky change should have a rollback. Use a fixture root for tests. Paths/names are suggestions until source audit.

## M0 — reference audit and reproducible baseline

**Deliverable:** `docs/REFERENCE-FINDINGS.md`, `docs/BUILD.md`, initial `docs/PROGRESS.md` and a documented pin for each upstream.

- Check user-supplied repository layout; inspect git status/HEAD/tag of Rune and PartyDeck. If missing, report and ask before cloning or replacing user files. Record exact commits and dirty status. Confirm v0.8.7-f or actual device build; do not assume latest. Locate LICENSE/COPYING/third-party notices and plan attribution.
- Inspect Rune examples/hello, crate README, local AGENTS and current architecture; run minimally supported example; identify explicit build command, headless PNG/tree/scripted input command, Linux dependency requirements, Rust toolchain.
- Read PartyDeck's source for controller enumeration/grouping, profile identity, lifecycle, Gamescope, Bubblewrap, KWin, GamingModeLauncher. Inventory source modules/symbols and dependencies in 08 template. Identify minimum runtime code subset, note coupling with UI/global state. Inspect known working launch logs on user device if supplied; sanitize.
- Read v043 reference, run `python3 -m unittest -v` in reference or temporary copy. Understand why absolute canonical Prism data + unique launcher roots fixed old failures. Record tested vs mock vs unknown.
- Identify SteamOS native build/package constraints. Never install system dependencies via sudo, modify read-only SteamOS system or upgrade user launcher without permission.

**Exit gate:** upstream pins documented, actual APIs checked, at least Rune minimal build/headless smoke attempted and results recorded, legacy unit test results recorded, PartyDeck runtime extraction map and reproducible baseline instructions present. If a hardware baseline is not accessible, label it pending and don't pretend it ran. If Rune can't build due to environment, stop at blocker with exact errors; don't switch GUI frameworks.

## M1 — native Rune lobby from fixtures (first UI milestone)

**Deliverable:** minimal Rust app opens a real native Rune window; deterministic fixture mode. No real process launches or modifications to Prism.

- Create Rust workspace, edition/toolchain compatible with pinned Rune, dependency pin, lockfile, app entrypoint. Start from official minimal example and deliberately expand.
- Model fixture packs, players, controllers, layout, server preferences; pure action/state reducer. Test duplicate assignment and layout selection basics independent of UI.
- Build original one-screen lobby described in 02. Include pack picker, player rows, remembered/disconnected state, assignment modal (fixture events), layout picker, server field, settings/about/log placeholder behavior and Play. Buttons must have real fixture-state actions, not inert decorations. Play shows simulated validation and launch state, clearly labeled as fixture.
- Mouse, keyboard and focus navigation first; no live controller API until M3. Implement visible focus and Esc/back. Use stable IDs and accessibility roles as supported.
- Verify using Rune's actual pinned headless tools: save rendered PNGs and inspect tree; test scripted select/change/back/play. Check 1280×800, 1280×720, 800×600, two and four players and no packs. Fix clipping and unreachable controls; record commands.

**Exit gate:** app compiles and runs, unit tests pass, actual headless screenshots/tree produced or documented environment blocker, fixture Play does not spawn Minecraft, UI matches product brief. User can review screenshots; stop and report before enabling real side effects.

## M1.5 — lobby redesign (presentation/interaction refactor)

**Deliverable:** restructure the working M1 fixture UI into the approved neutral console multiplayer
lobby plus interactive actual-geometry split-screen canvas, without changing domain contracts or
starting M2.

- Read and implement the approved design system, layout, components, navigation and responsive rules
  in [`docs/redesign/00-REDESIGN-BRIEF.md`](redesign/00-REDESIGN-BRIEF.md) and its linked documents.
  New visual guidance supersedes older `docs/02-UI-UX.md` where they conflict.
- Keep the pinned Rune revision, pure `decksplit-core` as source of truth, all M1 fixture actions and
  the fixture-only/no-real-side-effects boundary. Add pure support only where needed for the UI
  (stable player palette, preview aspect-fit transform, server draft, roster swap/join helpers).
- Verify native screenshots/trees and scripted interactions at 1280×800, 1280×720, 800×600 and
  1920×1080, inspect the full-size PNGs, fix clipping/focus/responsive defects, update
  `docs/PROGRESS.md`, and stop for user approval before M2.

**Exit gate:** reviewable before/after screenshots and acceptance matrix S01–S17, pure/scripted checks
passing, M1 functionality preserved, no real launches/device access/Prism edits, and explicit
limitations recorded. See the M1.5 section of `docs/PROGRESS.md` for commands, evidence paths and
observations.

## M2 — read-only Prism catalog and configuration

**Deliverable:** real discovered base pack list and persisted harmless preferences; no game launch.

- Implement root selection/default, portable executable detection, discovery and parser for instance.cfg/mmc-pack.json plus icons. Either bridge to legacy Python catalog or implement pure Rust read-only parser with fixtures; choose smallest verified solution.
- Exclude generated IDs using existing v4 state. Show duplicate names disambiguated by ID. Correct missing/stale/invalid catalog states and Open Prism button. Use background worker with generation tokens.
- Persist new native preferences separately from legacy config, atomic write/migration. Per-pack layout/server and global last selected pack; retain current settings in existing script installation.
- Validate missing Controlify recommendation at catalog stage if metadata available; no launch blocker. Catalog can display unknown status until scanned.
- Provide fixture root option to avoid live data changes, unit tests for invalid configs, duplicate names, renamed base, path safety. Test on user's Deck read-only.

**Exit gate:** actual Prism base packs visible, no player clones in selection, user can switch packs and catalog rescans automatically after editing Prism. Existing v4 files untouched.

**Implementation status (2026-12-20):** host-verifiable M2 scope implemented and verified against the synthetic fixture root and temporary live copies: read-only catalog, generated/legacy clone exclusion, duplicate-name disambiguation, missing/stale/invalid/prefs states, Open Prism, background worker with generation/root tokens, atomic native preferences schema 1, per-pack layout/server + global last pack, nonblocking Controlify-unknown warning, path-safety tests, and live headless checks (see `docs/PROGRESS.md`). Actual user Deck/real Prism read-only validation is still pending because no physical Deck or real user Prism data was available; no game launch.

## M3 — actual controller discovery and remembered assignment (no game launch)

**Deliverable:** hotplug-aware player lobby with persistent one-to-one binding.

- Reuse PartyDeck's enumerator or wrap appropriate Linux APIs after M0 audit. Convert device metadata into stable fingerprint evidence and live grouped nodes; preserve runtime-compatible grouping.
- Implement matching confidence and ambiguity rules in 04, persist global player links securely. No per-event UI I/O, no global grab or permission modifications. Capture mode accepts deliberate button press, supports cancel.
- Add controller navigation to Rune UI through app-level input actions; test stick repeat/deadzone, focus traversal, modal priority, back/confirm. Do not inject global key events.
- Use labeled fixture replay for reconnects, identical controllers, device reordering and virtual duplicates. Test real Deck built-in controller + external controller + disconnect/reconnect.
- Implement remembered controller / unresolved labels and ability to reassign, edit or remove mapping intentionally. Player alias remains independent of controller key.

**Exit gate:** two actual controllers recognized and assigned, app restart/reconnect in different order restores reliable assignments; ambiguous devices require confirmation; no physical input leaking into other app actions during capture; no Minecraft process spawned.

**Implementation status (2026-12-20):** host-verifiable M3 scope implemented and verified with `decksplit-platform` read-only sysfs/evdev discovery/replay, SHA-256 opaque fingerprints, grouping/virtual duplicate filtering, pure controller navigation/matching, persisted players/bindings in `decksplit-native.json` schema 1, live reconciliation and deliberate capture waiting, synthetic controller scenes and 17 live headless cases (see `docs/PROGRESS.md`). Actual Steam Deck built-in + external controller discovery/hotplug/capture/navigation and input-leak hardware validation remain pending because no physical Deck/controller hardware was available; no game launch, grab, permission or global input change was added.

## M4 — runtime extraction and harmless isolation test

**Deliverable:** CLI/adapter can start two isolated test programs using the pinned PartyDeck runtime, independently of Rune.

- Build known working upstream runtime or use proven packaged dependencies, compare exact sanitized command arrays/env and outputs. Extract minimal runtime path behind interface (plan -> start slot -> stop/reap), keep attribution. If code tightly coupled, use a small temporary adapter rather than rewriting input masks. Do not remove upstream submodules before establishing build.
- Implement geometry calculator and spawn/supervise lifecycle, preserve Gamescope/KWin integration. Use per-slot test program that reports display size and which controller it sees/responds to. Verify input grouping and actual isolation.
- Test Desktop Mode first, then Gaming Mode via the documented shortcut strategy. Launcher may be hidden during gameplay; verify focus and return flow.
- Test graceful stop, forced cleanup of owned child process group after timeout, one failed slot, cancellation, stale device paths, dependency missing; no unrelated process kill.

**Exit gate:** real two-slot harmless isolated programs operate with correct assigned controllers and panel size, return to lobby, no orphans or global permission changes. If blocked by source/license/dependency/platform issues, preserve old v4 as fallback and stop before game launches.

**Implementation status (2026-12-21):** host-verifiable M4 scope implemented and verified with a new `decksplit-runtime` crate: pure PartyDeck-compatible Gamescope/Bubblewrap command planner, dependency/executable/stale-device validation, KWin script assets and DBus/Gaming Mode command planning, owned process-group supervision (SIGTERM grace, SIGKILL timeout, reverse cleanup/reaping, sanitized logs), `decksplit-runtime-cli` and harmless `decksplit-slot-probe`. Local direct-bwrap two-slot isolation used synthetic evdev/js/hidraw mappings and verified assigned-controller visibility/button decoding, masked unassigned devices, configured panel rectangles, graceful cancellation, forced stubborn-descendant cleanup, failed slot reporting, missing dependency/stale path errors and unrelated-process safety (see `docs/PROGRESS.md`). This host has no `gamescope`; real Gamescope nested-display panel size, KWin DBus script integration, Desktop/Gaming Mode focus/return and physical-controller/Deck validation remain pending and were not claimed. No Minecraft/Java launch or device grab/permission change was added; `--display direct` is an explicit local-only test backend without nested displays.

## M5 — legacy Prism backend bridge and first real Minecraft session

**Deliverable:** native app orchestrates two actual Minecraft clients in isolated slots using existing backend behavior.

- Add explicit-player bridge command to maintained copy of legacy backend (not reference). Remove dependency on PartyDeck profile HOME inference for new path, but keep old legacy launch intact. CLI accepts stable base ID, alias, server and optional account; safely validate inputs, maintain per-player lock through actual Java exit. Document structured event/exit interface.
- Create/reuse persisted clones with legacy IDs; preserve existing v4 state. Add registration without .pd2 handler requirement where appropriate. Ensure warm cache/Java and explicit unique runtime data roots as v4. Do not use shared single-instance Prism dir.
- Session coordinator calls bridge from inside each isolated Gamescope/Bubblewrap slot with explicit player identity. Carry mod sync, account selection, fullscreen, Controlify overrides and user logs. Do not surface secrets. First test one slot, then two.
- Make Play transition to preparation/launch status, support cancel and clean return. Warn if Controlify absent; game still launches. Confirm correct aliases, no account chooser, correct instance visible in main Prism, fullscreen available and no cross-control.
- Set optional server using supported Prism argument; test manual LAN first, then remote compatible dedicated server. No auto-disable auth. Do not promise online aliases.

**Exit gate:** two real games launch and play together on Steam Deck, selected pack and player data persist, no manual PartyDeck UI or handler setup for new native flow. Known-working v4 still works independently. Record real hardware observations, not just mocks.

**Implementation status (2026-12-21):** host-verifiable M5 scope implemented and verified with a maintained `backend/` copy of legacy v0.4.3 plus explicit-player `bridge.py`, Rune-independent `decksplit-runtime` session plan/parser and `decksplit-session-cli`, app live Play preparation/launch/cancel/clean-return/failure UI, and `scripts/session_smoke.py` using temporary fixtures, fake Prism/Java and direct-bwrap slots (see `docs/PROGRESS.md`). Real Prism accounts/fullscreen, actual Minecraft/Java launch and per-player lock through Java exit, two real clients on a server, physical Steam Deck/controllers, Gamescope/KWin Desktop/Gaming Mode and v4 coexistence hardware validation remain pending because no physical Deck/Prism/`gamescope` hardware was available on this host; fixture/synthetic Play remains simulation-only.

## Post-M5 — automatic latest Prism Launcher setup (requested 2026-12-21)

**Deliverable:** first live start (or any missing portable Prism executable) automatically obtains the
latest stable Prism Launcher from official GitHub releases without bundling/redistributing Prism or
touching existing user files, with visible progress, retryable failure and deterministic offline
disable.

- Implement `decksplit-prism` release lookup/parser and downloader/extractor: unique stable
  non-draft/non-prerelease Linux x86-64 Qt6 portable `.tar.gz`, official origins, advertised size
  and optional `sha256:` verification while streaming progress, safe archive path/symlink/special
  file validation, shallowest executable selection, atomic fresh install to `<root>/PrismLauncher`
  or skip-existing merge preserving existing files/`instances/`, rejection of symlinked/malformed
  roots/targets and stale-attempt/error reporting. Default managed root is
  `<executable directory>/data` (next to the app binary; an existing legacy
  `<executable directory>/partydeck-minecraft` is renamed to `data` when `data` is absent so
  existing Prism/player/preferences data is preserved, while `--root`/`DECKSPLIT_ROOT` still
  override without migration and hidden temp instance folders like `.tmp` are ignored silently).
  Reuse existing `flate2`/`tar`/`ureq` deps plus a path dependency on `decksplit-platform`
  streaming SHA-256; no framework switch.
- Integrate background installer worker/state into `decksplit-app` live catalog: auto-start once
  when a live scan lacks `prism_exe`, progress phase/bytes in lobby, pack picker and Settings,
  `Install Prism`/`Retry install` actions, `Installing`/`InstallFailed` catalog states, automatic
  rescan on success, and `--no-prism-install`/`DECKSPLIT_NO_PRISM_INSTALL=1` disable.
- Keep fixture/synthetic modes simulation-only (add `catalog-installing`/`catalog-install-failed`
  previews and scripted retry check), pass `--no-prism-install` in deterministic live/headless
  tests, and cover fresh install, merge/preserve, unsafe archive/link/target rejection, local HTTP
  progress/digest/size verification and a real ignored GitHub download/extract test.

**Implementation status (2026-12-21):** implemented and host-verified (real temporary-root GitHub
download/extract with Prism 12.0.0, workspace tests 122 passed + 1 ignored after follow-up fixes,
backend 38 tests OK, headless 92/92, scenes 141/141; see `docs/PROGRESS.md`). Exit gate remains partial until a real
Steam Deck run verifies first-start install/extraction and Prism's own
first-run/account/Minecraft launch with the managed root; offline/future GitHub API changes
surface as retryable install failures.

## Post-M5 — controller/display/Controlify/root follow-up (requested 2026-12-21)

- **Deliverable:** Start button quick-connects an unowned controller to the first available player;
  controller input is ignored while the app window is unfocused; default Play falls back to direct
  Bubblewrap when Gamescope is absent; Controlify detection reads exact mod metadata instead of
  filenames; default managed root is `<executable dir>/data` with legacy
  `partydeck-minecraft` migration preserving files.
- **Implementation status (2026-12-21):** host-verified via unit/integration tests, real local
  Controlify 4.1.0 JAR detection in the existing managed root (now `target/debug/data`), workspace
  121 passed + 1 ignored, backend 36 tests OK, headless 92/92 and scenes 141/141. Physical Steam
  Deck/Xbox/hardware validation of Play, focus and controller capture remains pending.

## M6 — persistence and advanced pack management

**Deliverable:** robust repeat-session behavior plus existing v4 features.

- Multiple arbitrary packs, stable generated name/ID mapping. Reopen app with remembered pack/layout/server/controllers; disconnected players remain absent.
- Validate legacy mod inheritance behavior with real base additions/removals, player additions/replacements/disabled mods, independent mode. Document file-name update limitation, backups and loader mismatch behavior. No automatic world upgrades.
- Controlify optional detection, global overrides editor/launch merge, modern exclusive fullscreen, older versions fallback. Verify schema 17 guide scales both 2, unrelated fields preserved, missing config safe. Preserve existing customized override file.
- Settings pages: root, player modes, per-pack default server, override JSON (can open external editor), logs and diagnostics. Add explicit repair/manage action; no automatic deletion.
- Optional per-player launcher account association only to legitimate existing account. Confirm no secrets in logs. Provide migration preview from older generated instances; no auto-copy old overlay worlds.

**Exit gate:** real two-pack/two-session test, per-player mod changes preserved, correct persistent identities on reconnect, user can continue editing packs from Prism.

## M7 — multi-player layouts, session robustness and performance

**Deliverable:** polished 1–4 player flows as supported by Deck.

- Add validated 3/4-player geometry/slot options; nested display size and controller masking per slot. Test Steam Deck internal screen and external display only if available, note requirements.
- Per-slot failures and user actions: cancel/startup retry, stop all, optional retry one slot when cleanup proven; hotplug during session status (live remap extra milestone if upstream supports).
- Benchmark launcher idle and gameplay overhead, memory/CPU, compare baseline PartyDeck+script with native UI. Remote server vs LAN controlled A/B, use same world/settings/player count. No unmeasured performance claims.
- Verify input focus when Steam overlay/system menus invoked and gameplay returns. Avoid constant Rune redraw while idle, close/hide UI safely during session.
- Long repeated sessions, suspend/resume and network disconnect; clear orphan handling, no saves corruption or global input trapping.

**Exit gate:** tested support matrix with feasible player counts, no misleading promises for unsupported configurations. Meets usability and performance requirements or explicit limitations.

## M8 — server tool UX (optional, independent)

**Deliverable:** existing server generator remains usable, optional GUI entry to run and open output.

- Retain v043 generator/rsync wrapper, test real SPC generation with compatible pack where user permits network and Java. Do not wire into Play. Show generated location and logs, not false completion.
- Optional GUI advanced tool chooses base, launches separate generator, displays progress/result; private deployment script remains local, never automatically runs remote server modifications. Require review, dry-run, explicit remote identity and destination.
- Ensure update does not overwrite local private script, secrets, world or auth settings. Document support and limitations.

**Exit gate:** local generator tested or explicitly mocked-only; remote server deployment never performed without user authorization and real test acknowledgement.

## M9 — packaging, migration and public release

**Deliverable:** reproducible x86_64 Linux/SteamOS release artifact, original interface, no manual developer setup.

- Use pinned Rune build, Cargo.lock, licenses and attribution; package through verified Rune tooling or archive/AppImage after runtime compatibility test. Check Gamescope/host bwrap and native dependencies. Don't assume Flatpak or AppImage works just because a generic Rune app does.
- Build in a clean environment; no ref/ runtime dependence, no dev paths. User-local install under home, optional Steam shortcut, Desktop entry. No root/System mutation. Update preserves existing files, config and custom wrappers. Separate staged backup and rollback from earlier v4.
- Include documentation: installation, first Prism setup, controller assignment, pack sync, connect to server, logs/diagnostics, known limitations, dependency licenses.
- Public distribution legal check: MIT notices for reused code plus third-party assets/deps/Gamescope etc.; don't ship Minecraft proprietary binaries or account data; download via official mechanisms. Do not redistribute user's private files.
- Security review for paths, process handling, download pin/checksum, no secrets, shell arguments, remote Auth policy. Threat model runtime as compatibility isolation not full security.

**Exit gate:** clean install and upgrade on real Deck with tested release artifact; reproducible documented build; no broken old v4 recovery path. Mark untested distro/platform support explicitly.

## Progress file format

Create/update `docs/PROGRESS.md` after each milestone:

```markdown
## M1 — date / commit
- Status: complete | partial | blocked
- Implemented:
- Tests executed (exact commands + results):
- Screenshot/tree artifacts:
- Actual hardware tests (or pending):
- Decisions/deviations:
- Known flaws:
- Next smallest task:
```

No skipping milestones silently. If user reprioritizes, record decision. Never treat passing a mock as validating Gamescope, accounts, fullscreen or real controller isolation.
