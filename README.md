# DeckSplit native — M1 fixture lobby

Original native Rust/Rune lobby for split-screen Minecraft on Steam Deck. **M1 is fixture-only:
it launches no game, reads no Prism/user data and performs no input masking.** M2+ (real Prism
catalog, Controller discovery, runtime extraction) has not been started.

## What exists

- `crates/decksplit-core` — pure reducer, fixture model, controller assignment/conflict rules,
  alias/server validation, layout geometry and geometry tests. No Rune/OS/process/global state.
- `crates/decksplit-app` — native Rune UI: pack picker, 2–4 player rows with
  remembered/disconnected/unassigned/ambiguous/conflict states, assignment capture modal,
  layout picker/preview, optional server field, preflight warnings vs blockers, nonblocking
  Controlify warning, fixture logs/settings/about, and clearly labeled fixture Play simulation
  (running/stop/failure/retry).
- `fixtures/lobby.json` — synthetic packs/players/controllers (embedded in the binary; no runtime
  `ref/` dependency).
- `scripts/headless/` — reproducible Rune headless scene renderer and 25 scripted interaction
  checks.
- `docs/` — supplied design/handoff docs plus `REFERENCE-FINDINGS.md`, `BUILD.md`, `PROGRESS.md`.
- `ref/` — read-only reference checkouts/snapshots (ignored by git, never modified at runtime).

## Quick start

```bash
cargo build -p decksplit-app --locked
./target/debug/decksplit-app                  # interactive native window
cargo test --workspace --locked               # 23 tests
python3 scripts/headless/run.py               # 25 scripted headless checks
python3 scripts/headless/scenes.py            # 42 scene PNG/tree artifacts
```

See `docs/BUILD.md` for exact commands, environment requirements, headless flags/artifacts and
review checklist; `docs/PROGRESS.md` for milestone status; `docs/REFERENCE-FINDINGS.md` for the
pinned Rune/PartyDeck/v0.4.3 audit and hardware gaps. Generated `artifacts/` and `target/` stay out
of git (`--scale 1` artifacts are exact logical pixels at 1280×800, 1280×720 and 800×600).

## Controls and scope

- Keyboard: Tab/Shift+Tab move focus, Enter/Space activate, arrows move within controls, Escape
  closes modals or stops the simulated session. Mouse is supported. Visible focus rings and
  compact 800×600 focus auto-scroll are included.
- Every Play path is simulation-only and labeled as such. No Minecraft/Prism/PartyDeck process is
  spawned and no device permissions or v4 installation files are touched.
- Hardware validation (Steam Deck Desktop/Gaming Mode, real controllers, Gamescope/KWin, Prism
  bridge/accounts/Minecraft) is pending and listed in `docs/PROGRESS.md`.

## License

DeckSplit source is MIT (`LICENSE`). Preserved reference notices and provenance are in
`THIRD_PARTY_NOTICES.md` and `docs/REFERENCE-FINDINGS.md`.
