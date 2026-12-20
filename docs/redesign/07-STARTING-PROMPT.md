# Starting prompt — DeckSplit M1.5

Copy the text below into the coding LLM in the existing project root after extracting `docs/redesign/`.

---

You are the lead Rust/Rune engineer working on **DeckSplit**, our native Minecraft Java split-screen launcher for Steam Deck. M0 and M1 have already been implemented; do not restart the project. I reviewed the M1 screenshot and want a substantially better visual design before M2.

I approved the **hybrid multiplayer lobby + interactive split-screen canvas** concept. The new specification is in `docs/redesign/`. Read `00-REDESIGN-BRIEF.md` and every linked document, in order, then inspect existing code, tests, `docs/BUILD.md`, `docs/PROGRESS.md`, earlier architecture and implementation plan. Follow local repository instructions and actual pinned Rune examples under `ref/rune/`. Use the current Rune version; don't invent APIs, upgrade it without reason, switch toolkit, embed a web UI or modify reference clones.

## What I want

The current UI looks like a heavily green-tinted developer configuration dashboard. Redesign it to feel like an original, polished console multiplayer lobby.

At 1280×800:
- Neutral charcoal background; restrained surfaces, large readable typography, comfortable spacing; mint primary action, blue/violet/amber/teal player colors.
- Compact header with DeckSplit and Settings, a visible fixture mode indicator.
- One wide pack selector strip with current modpack icon/name/version, Change and existing Open Prism action. Hide actual IDs in details/picker, not the normal lobby.
- Main composition: left, two spacious player cards (compact 2×2 for 3–4 players), showing name/avatar, friendly controller and connection state; one Add player affordance. Right, an accurate proportionally scaled preview of actual screen geometry, using the same stable player colors/names, with selectable regions and layout options below.
- Activating a player card or region opens the same details/assignment workflow. Provide an explicit tested fixture-only swap positions action if current domain permits it; swapping must not reassign controllers or aliases.
- Connection settings condensed to a LAN/server row opening a real draft/apply/cancel dialog.
- Sticky footer with compact readiness/meaningful blocker or warning, Details where needed, and a single prominent "Simulate Minecraft" action. No permanent Preflight panel; no serials, stable IDs, redundant badges, technical filler or decorative empty panels.
- All existing M1 functionality preserved, including settings/log/about, pack/player/layout/server actions, validation and fixture simulation. Nothing real is launched.
- Controller-first focus navigation: focus distinct from selected item, deterministic semantic focus keys, working mouse/keyboard, modal trap/cancel/focus restore, simulated gamepad navigation as supported. Do not claim real gamepad handling from fixture actions.

Use the layout measurements, component specifications, color/typography tokens, responsive rules and acceptance matrix in the redesign documents. If actual Rune capabilities require a deviation, implement the closest usable alternative and document it. Do not simply recolor the old dashboard; visually restructure it into the approved hybrid.

## Work incrementally

1. **M1.5a:** examine source and current working tree, run original tests, capture native baseline screenshot(s), inventory existing actions and actual Rune tooling. Record findings.
2. **M1.5b:** neutral design system, header, pack strip, footer and responsive shell.
3. **M1.5c:** player cards and shared-color interactive actual-geometry canvas; layout and fixture player interactions; identity-safe swap where possible.
4. **M1.5d:** dialog polish, LAN/server row, status/details, regression checks.
5. **M1.5e:** responsive layout, focus/navigation and visual correction passes.
6. **M1.5f:** native screenshot matrix, automated tests, progress report and final review.

Do not rewrite the domain model just to change appearance. Domain state remains the single source of truth; preview uses existing pure geometry. Preserve existing stable IDs, player assignment rules, layout enum semantics, server validation and optional Controlify warning. Keep all changes fixture-only: no real Prism read/write integration, account operations, controller access/masking, actual game launches, Gamescope/Bubblewrap integration, real network requests or M2 tasks. No changes to ref directories or prior working installation.

## Required verification

Use the project's existing pinned Rune screenshot/headless/tree/scripted input methods. Capture actual native before/after screenshots at 1280×800 (normal 2-player and 4-player), 1280×720 and 800×600, plus the state matrix in `docs/redesign/06-IMPLEMENTATION-PLAN.md`. Inspect the screenshots visually at full size. Fix clipping, spacing, focus visibility, cramped controls, inappropriate colors and unnecessary technical text. A compile-success or generated web mock is not proof of the Rune UI.

Test core actions, focus/selection separation, modal cancel, controller assignment uniqueness, layout geometry, stable player colors/IDs after reorder, server draft validation, and no real side effects. Keep previous tests passing. Record commands actually executed and observations; report unsupported Rune tooling and pending Steam Deck hardware checks instead of inventing test results.

Update `docs/PROGRESS.md` with M1.5 results, actual screenshot paths, limitations and the next step. Add M1.5 to main roadmap and note that new visual guidance supersedes older lobby spec. Do not overwrite old milestone history.

**Stop after M1.5 is reviewable. Do not implement M2.** Give me before/after screenshots, build/run commands, test results and any known flaws, so I can approve the redesigned UI before continuing.

---
