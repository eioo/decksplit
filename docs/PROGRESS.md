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
