# DeckSplit Native — implementation handoff

**Project:** a Minecraft Java Edition split-screen launcher for Steam Deck / SteamOS, written in Rust with Anomaly's Rune native GUI. The existing DeckSplit scripts and a known-working PartyDeck runtime are the baseline. This is a new application, not a Minecraft mod and not a general-purpose game launcher.

**Do not implement the whole roadmap in one change.** Start with the audit and a minimal Rune shell. Use the milestone checkpoints in [06-IMPLEMENTATION-PLAN.md](06-IMPLEMENTATION-PLAN.md). The user wants to test incremental versions on actual Steam Deck hardware.

## Expected repository

```text
decksplit/
  docs/                         # these design and handoff files
  ref/
    rune/                      # user clones anomalyco/rune
    partydeck/                 # user clones partydeck/partydeck
    decksplit-v043/            # supplied legacy DeckSplit source + tests (reference)
  Cargo.toml                   # new application workspace; milestone 1
  Cargo.lock                   # commit for reproducible app builds
  crates/                      # new code, NOT modifications to ref/
  assets/                      # original DeckSplit artwork / permitted icons
  fixtures/                    # synthetic test data only
  scripts/                     # developer build/test/release utilities
  THIRD_PARTY_NOTICES.md
  .gitignore
```

The archive contains `docs/` and a snapshot of the previous DeckSplit scripts in `ref/decksplit-v043/`. It does not contain cloned Rune or PartyDeck repositories. Extract from the repository root; the two clones can be added independently. Do not copy private accounts, saves, hostnames or deployment credentials into the source repository. Merge appropriate ignore rules into your existing .gitignore: /target/, /ref/rune/, /ref/partydeck/, **/__pycache__/, *.local.sh, *.local.json, accounts.json, *.log. Do not ignore the supplied reference snapshot by accident if you want to version it.

## Reference checkout and version policy

```bash
mkdir -p ref
git clone https://github.com/anomalyco/rune.git ref/rune
git clone https://github.com/partydeck/partydeck.git ref/partydeck
# Existing clones: do not clone over them. Inspect the worktree first.
git -C ref/rune rev-parse HEAD
git -C ref/partydeck tag -l 'v0.8.7*'
git -C ref/partydeck rev-parse HEAD
```

PartyDeck **v0.8.7-f** was visible in the user's working Steam Deck screenshots. Verify the actual installed release/commit and tag locally before pinning. Where the matching tag exists, use a detached checkout for reference (only if the worktree is clean and the user wants it):

```bash
git -C ref/partydeck checkout --detach v0.8.7-f
git -C ref/partydeck submodule update --init --recursive
```

Do not blindly build a newer PartyDeck release; preserve the working runtime and test against it. Rune is pre-release: record the actual checked-out commit and use an immutable revision. Its README recommends pinned git dependencies for downstream apps; a local path dependency may be convenient for initial offline development only if the checkout's workspace supports it. Record the chosen approach and exact revision; never mix different Rune revisions.

The new application must not depend at runtime on the user's `ref/` directories. Retain the MIT notices of Rune and PartyDeck and the necessary notices for any reused/redistributed dependencies; audit at the pinned revisions. Keep copies of license texts where required.

## Reading order

1. [01-PRODUCT-SPEC.md](01-PRODUCT-SPEC.md) — user goals, scope, complete session flow.
2. [02-UI-UX.md](02-UI-UX.md) — visual direction, interaction, Steam Deck focus model.
3. [03-ARCHITECTURE.md](03-ARCHITECTURE.md) — boundaries, data, runtime bridge, process lifecycle.
4. [04-CONTROLLERS-AND-RUNTIME.md](04-CONTROLLERS-AND-RUNTIME.md) — the risky code: input discrimination and window layout.
5. [05-PRISM-MODS-AND-SERVERS.md](05-PRISM-MODS-AND-SERVERS.md) — carry over existing behavior without breaking installations.
6. [06-IMPLEMENTATION-PLAN.md](06-IMPLEMENTATION-PLAN.md) — milestone-by-milestone tasks, checkpoints and exit gates.
7. [07-TESTING-AND-RELEASE.md](07-TESTING-AND-RELEASE.md) — repeatable tests, Deck validation, distribution.
8. [08-REFERENCE-AUDIT.md](08-REFERENCE-AUDIT.md) — source inspection checklist and template for findings.
9. [09-STARTING-PROMPT.md](09-STARTING-PROMPT.md) — copy into the coding LLM.

## Evidence and limits

- User actually got two separate Minecraft instances running with isolated controllers inside PartyDeck. The user confirmed the v0.4.0 architecture worked except for startup fullscreen, and confirmed **Exclusive Fullscreen** fills the panels when toggled manually.
- v0.4.1 implemented explicit modern exclusive fullscreen, v0.4.2 implemented optional Controlify and profile overrides, v0.4.3 added server generation and remote deployment scripts. The latest source passed **27 automated fixture tests**; later real hardware behavior was not verified here. Do not claim those versions are proven on-device.
- Existing code uses a small PartyDeck handler root and real persistent Prism instances outside the PartyDeck overlay. This is the architecture to preserve.
- Rune and PartyDeck clones are not available in this handoff. No new Rust application has been compiled. The new coding agent must confirm exact source paths, APIs, dependency versions and native build requirements from those clones, not invent interfaces.
- Research consulted Dec 20, 2026: [Rune README](https://github.com/anomalyco/rune), [Rune plan](https://github.com/anomalyco/rune/blob/dev/PLAN.md), [PartyDeck source](https://github.com/partydeck/partydeck), [PartyDeck license](https://github.com/partydeck/partydeck/blob/main/LICENSE), [PartyDeck releases](https://github.com/partydeck/partydeck/releases). Local pinned source is authoritative if public docs differ.
