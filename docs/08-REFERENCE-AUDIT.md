# Reference audit checklist (milestone M0)

Purpose: make the coding agent derive real APIs from the supplied local source. Public web evidence is helpful context but local pinned revisions are authoritative. Copy findings into `docs/REFERENCE-FINDINGS.md`; this document is a checklist and not a claim that files have been inspected locally.

## Pin and license

```bash
git -C ref/rune status --short
git -C ref/rune rev-parse HEAD
git -C ref/partydeck status --short
git -C ref/partydeck rev-parse HEAD
git -C ref/partydeck describe --tags --always
git -C ref/partydeck submodule status
```

Record Rust version/cargo and host, actual upstream commit/tag, local dirty status, exact license files and required third-party notices. Do not run git reset/clean on a user's checkout. Preserve original notices for code copied or adapted; verify submodule/dependency licenses separately. Rune upstream [README](https://github.com/anomalyco/rune) describes pre-release pinning and headless capabilities. PartyDeck [README](https://github.com/partydeck/partydeck) describes runtime dependencies. Both expose MIT licenses in public repos; use local files as authoritative.

## Rune audit

- README, AGENTS.md, ARCHITECTURE.md, PLAN.md (planned vs implemented), Cargo workspace and examples/hello.
- Locate and run minimal native Linux example, headless PNG/tree/scripted input example; record actual commands/flags and required dependencies. Inspect `crates/rune/README.md`, `crates/rune-headless` and available component kit examples. Verify exact crate names and pin strategy.
- Determine native event/focus/keyboard API, background task/state update API, application startup and shutdown, window sizing/DPI, headless test driver, accessibility support, image loading. Verify what Rune handles and what must be app-level.
- Inspect documented pinning instructions for local mirror or git dependencies. Do not guess dependency versions, use unrelated rune scripting language crate, or patch arbitrary transitive crates.
- Check time and idle performance guidance. Use actual rendering results, not just compile.

## PartyDeck audit

Find real files and symbols (search starting at Cargo.toml, build.rs, src, res, dist, deps; exact files may differ by version):

```bash
rg -n 'gamescope|bwrap|Bubblewrap|kwin|GamingModeLauncher' ref/partydeck
rg -n 'controller|gamepad|joystick|evdev|udev|hidraw|SDL' ref/partydeck/src
rg -n 'Command::new|spawn\(|wait\(|kill\(|profile_unique_dirs|vertical_two_player' ref/partydeck/src
```

These search commands are suggestions, not API names. Ignore binary assets; trace call graph from GUI launch action to plan, controller list, command arrays, device masks, process supervision and teardown. Identify dependencies between runtime and UI structs, any global state, actual profile env and handler mounts. Locate resource paths and bundled/host runtime executables, KWin script and Gaming Mode script. Inspect how monitor rectangles and per-slot dimensions are computed and which version of Gamescope fork is used. Determine which controller interfaces are passed through vs masked, whether input mechanisms are virtualized and how hotplug handled. Don't blindly copy arbitrary security-sensitive shell commands.

Copy only required code with provenance recorded (source path, commit, license and modifications). If extraction too coupled, document small adapter rather than rewriting the whole runtime in milestone 0. Verify whether build/dependency download features are necessary; unnecessary Proton/Goldberg not bundled. Retain the known-working v0.8.7-f binary/source until end-to-end equivalence.

## Legacy DeckSplit audit

Inspect these actual functions in `ref/decksplit-v043/decksplit4.py`:
`initialize`, `bases`, `key`, `player_id`, `ensure_player`, `synchronize`, `runtime`, `launch`, `configure_fullscreen`, `match_slot_size`, `has_controlify`, `apply_controlify_overrides`, `set_mode`, `handler`. In `decksplit.py` inspect `instance_dir`, `game_dir`, `clone`, `manifest`, `pack_signature`, `same_core_with_runtime_changes`, `choose_launch_account`, `set_instance_account`, `partydeck_profile`, `require_closed`, `steam_shortcut`, `atomic`. Review test_v4.py/test_serverpack.py and README.md. Current v4 launch derives alias from PartyDeck HOME; replace narrowly with explicit validated alias in a new bridge path, preserve old command.

Check serverpack.py and wrapper independently. Do not run remote script automatically. Run unit tests, note mocked vs genuine. Investigate potential process lock issue if Prism exits early before Java; new supervision must not release prematurely. Note current manifest hashing cost and backup retention, but defer optimization until behavior is reproduced.

## Findings template

```markdown
# Reference findings — [date]
## Pins
- Rune commit:
- PartyDeck installed build / source commit:
- Legacy version:
- Rust/cargo/OS:
- License paths:
## Rune verified
| Capability | Actual file/symbol/example | Command/result | Open question |
|---|---|---|---|
| Native hello | | | |
| Headless PNG/tree/input | | | |
| Focus/navigation | | | |
| Worker state updates | | | |
## PartyDeck runtime extraction map
| Capability | Upstream path/symbol | Dependencies | Proposed reuse | Verified? |
|---|---|---|---|---|
| Input enumeration/grouping | | | | |
| Device isolation | | | | |
| Gamescope | | | | |
| Geometry/KWin | | | | |
| Gaming mode | | | | |
| Process cleanup | | | | |
## Legacy bridge
- Current canonical IDs and state:
- Launch command/protocol:
- Needed narrow changes:
- Legacy tests:
## Unknowns / blockers
## First implementation slice
```

Evidence priority: actual local source and test results, then user device logs, then upstream docs. Never invent file/symbol names or claim controller support based solely on a README. Keep hardware test failures and pending items visible.
