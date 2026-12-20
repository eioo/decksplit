# DeckSplit native — M2 read-only Prism catalog

Original native Rust/Rune lobby for split-screen Minecraft on Steam Deck. **M2 is read-only
catalog and native preferences only: it launches no Minecraft/Java, performs no input masking or
controller discovery and never modifies Prism or legacy v4 state.** Real controller discovery,
runtime extraction/isolation and game launch are still ahead.

## What exists

- `crates/decksplit-core` — pure reducer, fixture/catalog model, controller assignment/conflict
  rules, alias/server validation, layout geometry and geometry tests. No Rune/OS/process/global
  state.
- `crates/decksplit-prism` — pure Rust read-only Prism catalog + native preferences: root
  resolution (`--root` > `DECKSPLIT_ROOT` > `~/partydeck-minecraft`), portable Prism executable
  detection, `instance.cfg`/`mmc-pack.json` parsing, safe icon checks, generated/legacy clone
  exclusion, duplicate-name disambiguation, deterministic sorting and locked/fsynced/atomic
  `decksplit-native.json` schema 1 persistence. Existing invalid/future/unsupported prefs files are
  reported and never overwritten.
- `crates/decksplit-app` — native Rune UI: live catalog worker with generation tokens, pack
  picker (base packs only, stable IDs, unknown Controlify label), 2–4 player rows with
  remembered/disconnected/unassigned/ambiguous/conflict states, assignment capture modal,
  layout picker/preview, optional server field, per-pack layout/server and global last pack,
  preflight warnings vs blockers, missing/stale/invalid/prefs-error catalog states, Open Prism
  (detected portable executable only), logs/settings/about catalog details, and clearly labeled
  fixture Play simulation (running/stop/failure/retry). Default mode remains the self-contained
  fixture lobby; `--root`/`DECKSPLIT_ROOT` enables the live read-only catalog.
- `fixtures/lobby.json` — synthetic packs/players/controllers (embedded in the binary; no runtime
  `ref/` dependency).
- `fixtures/prism-root/` — synthetic Prism root for tests/local demos (duplicate names, icons,
  renamed base, generated/legacy clones, malformed instance, harmless executable stand-in). Copy it
  to a temporary directory before running live mode so repository fixtures stay untouched.
- `scripts/headless/` — reproducible Rune headless scene renderer, 71 scripted interaction checks
  (including 9 live `--root` cases) and 38 scenes.
- `docs/` — supplied design/handoff docs plus `REFERENCE-FINDINGS.md`, `BUILD.md`, `PROGRESS.md`.
- `ref/` — read-only reference checkouts/snapshots (ignored by git, never modified at runtime).

## Quick start

```bash
cargo build -p decksplit-app --locked
./target/debug/decksplit-app                  # interactive fixture lobby (M1.5 scenes preserved)
./target/debug/decksplit-app --root /tmp/decksplit-m2-root  # live read-only catalog
DECKSPLIT_ROOT=/tmp/decksplit-m2-root ./target/debug/decksplit-app
cargo test --workspace --locked               # 49 tests
python3 scripts/headless/run.py               # 71 scripted headless checks
python3 scripts/headless/scenes.py            # 117 scene PNG/tree artifacts (38 scenes)
```

Live-mode example without touching repository fixtures:

```bash
cp -a fixtures/prism-root /tmp/decksplit-m2-root
DECKSPLIT_ROOT=/tmp/decksplit-m2-root ./target/debug/decksplit-app
```

See `docs/BUILD.md` for exact commands, environment requirements, headless flags/artifacts and
review checklist; `docs/PROGRESS.md` for milestone status; `docs/REFERENCE-FINDINGS.md` for the
pinned Rune/PartyDeck/v0.4.3 audit and hardware gaps. Generated `artifacts/` and `target/` stay out
of git (`--scale 1` artifacts are exact logical pixels at 1280×800, 1280×720 and 800×600).

## Controls and scope

- Keyboard: Tab/Shift+Tab move focus, Enter/Space activate, arrows move within controls, Escape
  closes modals or stops the simulated session. Mouse is supported. Visible focus rings and
  compact 800×600 focus auto-scroll are included.
- Prism is scanned read-only. `decksplit-native.json` is the only file written by live mode (in the
  managed root, not existing in the fixture root by default); legacy `decksplit-v4.json` is read
  only for generated-ID exclusion and never modified. `Open Prism` launches only a detected portable
  Prism executable or shows an error modal.
- Every Play path is simulation-only and labeled as such. No Minecraft/Java/Gamescope/Prism process
  is spawned for Play and no device permissions or v4 installation files are touched.
- Known limitations: no real Steam Deck/real Prism data validation yet; live players/controllers
  remain fixture data until M3; Controlify is unknown for real packs (nonblocking warning only);
  release builds lack Rune headless tooling flags (use debug for headless evidence); upstream
  `ref/rune` workspace `hello` smoke remains environment-blocked.
- Hardware validation (Steam Deck Desktop/Gaming Mode, real Prism root/instances, real controllers,
  Gamescope/KWin, Prism bridge/accounts/Minecraft) is pending and listed in `docs/PROGRESS.md`.

## License

DeckSplit source is MIT (`LICENSE`). Preserved reference notices and provenance are in
`THIRD_PARTY_NOTICES.md` and `docs/REFERENCE-FINDINGS.md`.
