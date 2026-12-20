# Testing, performance and release checklist

## Test philosophy

Distinguish three layers: deterministic pure/fixture tests, local integration tests against real binaries, and Steam Deck hardware tests. Mock tests do not establish controller isolation, real account behavior, fullscreen or performance. Don't claim a release-ready build until tested.

Use a temporary configured root for every automated side-effect test. Never place synthetic accounts or world data in actual home directory, access tokens, command logs or repository. Keep fixture Minecraft files tiny and synthetic. No network unless the test explicitly requires it and user allows. Test both GUI and headless behavior.

## Automated checks

| Area | Required cases |
|---|---|
| Catalog | arbitrary base names, duplicate names, stable IDs, generated copies hidden, malformed metadata, missing directories, unsafe links, renamed pack |
| State/persistence | schema version, atomic write, concurrent writers, corruption handling, stable mapping, legacy state unchanged, migration preview |
| Controller match | reliable identities, reconnect with different node, switched order, same GUID with/without serial, grouped interfaces, conflicting mappings, disconnected and virtual devices |
| Layout | 1–4 slots, even/odd resolutions, orientation, full bounds, no overlap, stable order |
| Session plan | unique player/controller per slot; alias validation; invalid endpoint; missing dependencies; no launch on blocker; no duplicate Play |
| Runtime | fixture command construction (no live spawn), child fail, end/cancel, cleanup only owned children, no shell injection, repeated sessions |
| Prism | lazy clone, stable identity, existing user data not replaced, per-player lock, canonical cache access, correct CLI args, legacy recovery |
| Mod sync | add/change/remove inherited, local addition/exclusion/replacement, changed filename caveat, independent, version mismatch, backup, failure rollback |
| Controlify | metadata exact ID, disabled mod, nonblocking absence, deep merge two profiles, schema preserve, bad JSON skip, first-run profile missing, override edits retained |
| GUI | focus order, responsive sizes, hotplug state, pack picker, modal confirm/cancel, invalid forms, warning vs blocker, launch failure/retry |
| Server | mock generator success/fail, checksum, selected base, output path, dry-run staging, explicit mods-only, backup/exclusions, private file preservation |

Prefer core unit tests, Rust integration tests for subprocess with harmless fixtures, and scripted Rune headless screenshots/tree. Current legacy suite:
```bash
cd ref/decksplit-v043
python3 -m unittest -v
```
Running reference tests is safe with fixture temp dirs; do not run the legacy installer itself against a test machine unless intended. Baseline 27 tests passed at handoff; report actual rerun.

For new Rust repo use whichever commands local Rune/toolchain supports and commit actual `Cargo.lock`. Baseline developer checks (adapt verified package names):

```bash
cargo fmt --all -- --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --release --locked
```

If native dependencies prevent a full workspace build, document the reason and test core separately. Don't disable warnings or fake tests to pass. Use local Rune source examples for exact headless invocation. Every visual checkpoint inspect PNGs at target resolution, and verify interaction element IDs via tree. No generic screenshot claims.

## Hardware matrix (user runs, developer records)

Record SteamOS version, Deck model, display mode, controller connection type, PartyDeck commit, Rune commit, Prism version, Minecraft version/loader, pack, and result. Do not include raw controller IDs or account data.

| ID | Scenario | Expected |
|---|---|---|
| H01 | Launch native app in Desktop Mode | Responsive, setup reads actual Prism packs |
| H02 | Gaming Mode shortcut | Controller nav, no unusable cursor-only flow |
| H03 | Two gamepads; assign Kalle/Alina | Press-to-identify correct physical devices |
| H04 | App reboot; reconnect reversed order | Reliable mapping restores, ambiguity prompts |
| H05 | Harmless isolation test x2 | Each test sees/responds only to assigned device, correct screen |
| H06 | Single Minecraft from chosen pack | Correct player clone, no unexpected prompts |
| H07 | Two horizontal 1280×800 | Both panels fill width, independent input |
| H08 | Two vertical | Left/right fill, UI readable |
| H09 | Real LAN/manual multiplayer | Separate identities connect as intended |
| H10 | Remote dedicated server | Optional endpoint applies correctly; auth appropriate |
| H11 | Quit one/both, cancel startup | No unrelated kill, no leaked processes or locks |
| H12 | Controller disconnect while playing | Status accurate, existing instance remains safe |
| H13 | Base mod add/remove, player overrides | Expected sync, untouched saves |
| H14 | Missing/disabled Controlify | Warning only, still launches |
| H15 | Existing Controlify schema 17 | Both guide scales 2, other values untouched |
| H16 | Second base pack, same players | Separate clones and correct names |
| H17 | 3 and 4 players (as hardware allows) | Geometry and isolation correct; document performance |
| H18 | Failed account/offline native library | Actionable diagnostic, no full config dump |
| H19 | Old v4 installation upgrade/rollback | Old data preserved, old path works |
| H20 | Fresh release artifact install | No reference checkout, no root required |

Stop at any critical data-loss/input-isolation failure, capture sanitized log, restore prior working release. Do not ask user to delete existing setup to retry. Repeat H07/H11 after any runtime refactor. User currently reports v0.4.0 dual launch working and manual exclusive fullscreen; later automated changes not yet confirmed.

## Performance methodology

The Deck renders separate clients, so don't imply moving server removes GPU cost. Capture idle GUI process CPU/RSS and during gameplay with two clients. Baseline same Deck, version, settings, pack, layout, world seed or same copied test world, render distance, frame rate limit, power mode; compare PartyDeck + v4 scripts to native launcher. Compare dedicated remote server vs integrated LAN separately, measure FPS/frame time, CPU utilization, memory, server TPS/load and network latency where available. Repeat sessions, note warm vs cold caches. Use observed medians and ranges; don't invent numbers. Keep logs/renders bounded and ensure Rune idle loop doesn't redraw unnecessarily. Goals: near-zero idle CPU when static, no extra heavy render/compositor per client, responsive controller navigation, no persistent large launcher memory after play beyond necessary runtime; concrete budgets chosen after baseline.

## Release / installation

- Start with a Linux x86_64 portable tarball and wrapper if that best matches proven PartyDeck SteamOS packaging. Rune CLI bundler may be used only after inspecting pinned docs and validating native packaged runtime. AppImage support is a later choice; avoid Flatpak dependency or changes to read-only system. User-local setup.
- Pin Rune commit and PartyDeck base commit, lock crates; release manifest records dependency versions/checksums. Don't fetch changing latest at every launch.
- Include runtime notices, source provenance and any required redistributable licenses. Don't bundle proprietary Minecraft binaries or auth data; use Prism's legitimate installation flow.
- Test on a clean Deck or isolated user directory. Preserve old v4 files/configs, personal wrapper and saves. No forced updates while active games. Rollback instructions, no secret logs, no remote deployment by default.
- Steam shortcut: create only if wanted, reuse established shortcut behavior, exit Steam before editing shortcut files if needed; preserve other shortcuts. Document disable Steam Input where required. Steam Gaming Mode visually tests navigation.
- Provide README quick start, diagnostics path, known limitations, reproducible build process, credits. Issue template includes sanitized log and versions, not accounts.json or full runtime folders.

## Severity policy

P0 data loss, unauthorized remote change, account credential exposure, input trapping/system-wide kill: stop release and fix immediately. P1 wrong player save/identity, input cross-routing, unclean shutdown, account prompts, fullscreen fails: block MVP completion until diagnosed or explicitly scoped. P2 UI clipping/focus, minor warnings or cosmetic issues: fix before public release; document if development prototype.

No test result should be interpreted as permission to operate remote machines or modify the user's actual installation without their consent.
