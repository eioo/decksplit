# M1.5 implementation roadmap and review gate

Perform the following in order. This is a targeted UI redesign on top of M1, not a rewrite or a new backend milestone. Read actual code, preserve current contracts and use the exact pinned Rune revision. Keep app buildable after each phase. Commit small changes if repository and user workflow permit; don't commit unrelated working tree changes, reset user work, update dependencies gratuitously, or edit ref clones.

## M1.5a — establish baseline

- Inspect repo status, existing build/run/test commands, pinned Rune revision, actual source modules, custom theming and focus/input mechanisms. Read local Rune instructions/examples and prior M0 findings; no external assumptions.
- Run existing M1 tests unmodified; record exact commands/results. Capture before screenshots at 1280×800 and 800×600 (1280×720 if easy). Use native headless command from current pinned Rune; inspect images. The user's screenshot is a visual reference, not a replacement for fresh baseline.
- Inventory current actions: pack selection/open Prism simulation, players add/assign/change/remove, warnings/status, layout options and geometry, server validation, settings/log/about, fixture simulation play. Record if anything is already absent or not functional. Preserve every real action. Do not invent backend support.
- Identify existing theme duplication and layout constraints that caused green panels, tiny text, excess empty area. Map component locations and decide smallest refactor. Write findings in docs/PROGRESS.md or a short M1.5 notes file.
- If build currently fails, record exact error, distinguish baseline failures, resolve safe local issues or report blocker. Don't swap framework or downgrade user app.

**Gate:** baseline commands, screenshot artifacts and action inventory recorded; no UI behavior changes yet.

## M1.5b — theme and shell

- Implement shared tokens in existing app style module using actual Rune types.
- Rebuild top header, single pack strip and sticky footer. Remove redundant green panel fills, debug labels and technical badges from normal surface. Keep fixture indicator and simulated action text.
- Introduce responsive main width/height constraints and base two-column layout. Use actual measured text; no screenshot absolute-position hacks.
- Add focus ring style, selected/rest states, minimum hit areas. Support 1280×800 and 1280×720 first. Confirm no redundant headings/subtitles and viewport fits.
- Keep existing settings/log/about accessible; consolidate behind settings entry. Preserve current behavior.

**Gate:** native render shows clear hierarchy and neutral surfaces; main actions still work. Existing tests pass or documented baseline issue.

## M1.5c — player cards + screen canvas

- Refactor player rows into reusable player card component, keyed by PlayerId. Use existing data source, colors, avatar, controller status. Add compact variant for 3/4 active. No raw serial/alias repeated unless actionable.
- Use deterministic stable color mapping and test on remove/reorder. Create join affordance with availability and fixture-only actions.
- Build actual proportional preview from current pure geometry. For each region use same player identity/colors with selectable region. Render no fake game textures or images.
- Add layout controls grouping. Verify selected versus focus independently. Update preview with real state selection, including Automatic.
- Implement same details dialog from card and canvas with existing assignment actions. Add explicit swap positions if safely implementable as pure existing state action. Test mapping invariants. No live input/grabs.
- Handle 0/1/2/3/4 states and unsupported options with actual policy. If current M1 geometry lacks a required fixture layout, report it and constrain preview to supported choices. Do not silently invent runtime support.

**Gate:** two-player screenshot at 1280×800 resembles approved hybrid; four-player compact layout and one-player state render; all actions affect only fixture state.

## M1.5d — details, server and warnings

- Move server text field to LAN/server dialog with draft/apply/cancel and existing parser.
- Replace large Preflight panel with footer status and expandable Details. Keep all blocker/warning semantics. Distinguish resolved diagnostics from actionable warning. Missing Controlify remains advisory. Disabled Play has explicit reason.
- Complete pack picker, details, join/assignment, settings menu and simulation state layouts. Keep controls functional; placeholder features clearly unavailable or simulated.
- Implement modal focus trapping and restoration following current Rune capabilities. Ensure long text and missing icon handling.

**Gate:** can navigate/change pack, add/change/remove player, change layout, change/cancel server, review issues, simulate Play and return; no real side effects.

## M1.5e — responsive and navigation hardening

- Implement responsive compact/narrow modes from 05; keep preview aspect and footer visible; scale via measured logical sizes. Check 1920×1080 if available.
- Verify stable focus IDs, actual selection state, keyboard Tab and arrows, Enter/Escape, pointer click, simulated controller actions where harness supports it. Test all modal transitions and disappearing player focus.
- Inspect actual screenshots and element trees. Iterate visually at full size, fix overlap, cut-off focus, inconsistent gaps, tiny labels and giant blank areas. Do not call milestone complete on first compile.
- Maintain reduced/no motion, no extra idle rendering. Check most frequent state changes are not unnecessarily recreating entire domain.

**Gate:** no unintentional overlap/clipping, main controls reachable and readable at target sizes, test matrix exercised with evidence.

## M1.5f — final verification and handoff

Run existing test suite plus new focused tests. Use actual commands from current project, e.g. Cargo workspace tests/fmt/clippy only when project supports them, and actual Rune screenshot/tree/input options rather than fabricated CLI flags. Report pre-existing failures separately. Verify fixture application never spawns real processes or edits Prism/PartyDeck. Check git diff stat/check if git repository; review changes for accidental API/behavior changes, no artifacts/secrets/ref writes.

## Screenshot evidence matrix

Save named actual PNGs under a gitignored local artifacts directory (or project convention); keep baseline and final images separate. Do not commit generated binaries. Give user exact paths; include useful images if coding environment supports attachment. The following is minimum acceptance plan; report any environment limitations.

| ID | Viewport | Fixture / interaction | Visual assertion |
|---|---|---|---|
| B01 | 1280×800 | M1 baseline | Before comparison |
| S01 | 1280×800 | 2 players top/bottom | Clear hierarchy, cards+accurate canvas, Play ready |
| S02 | 1280×800 | 2 players left/right | Actual split, names/colors stay bound |
| S03 | 1280×800 | 4 players | Compact cards, all visible, no clipping |
| S04 | 1280×800 | 3 players auto | Supported layout, Add tile |
| S05 | 1280×800 | 1 player | Full canvas, join affordance |
| S06 | 1280×800 | no players / missing pack | Meaningful empty state, block reason |
| S07 | 1280×720 | 2 players | No scroll required for core flow |
| S08 | 1280×720 | 4 players | Reachability, no overlap |
| S09 | 800×600 | 2 players | Scroll/reflow, footer reachable |
| S10 | 800×600 | 4 players | All accessible; no horizontal clipping |
| S11 | 1280×800 | player details + focus | Modal trap/visible focus |
| S12 | 1280×800 | server invalid draft | Error visible, Cancel works |
| S13 | 1280×800 | disconnected/ambiguous fixture | Clear status, appropriate action |
| S14 | 1280×800 | advisory vs blocker | Correct Play eligibility and Details |
| S15 | 1280×800 | simulation running/ended | Unambiguous fixture mode, return flow |
| S16 | 1920×1080 if supported | normal | Restrained max width, no giant cards |
| S17 | target size | long names, missing icon, duplicates | Readable, actual disambiguation available |

For S13/S14 use separate renders if necessary. Capture before/after same fixture where possible. If scenario is unsupported by actual current M1 fixture data, add only a small deterministic fixture or report reason. No real data. Inspect actual image pixels (not just filenames). Use scripted events and element tree to confirm focus and actions where supported. Screenshots alone cannot verify behavior.

## Automated behavior tests (adapt to existing suite)

- Existing M1 suite passes; no regression to core validation.
- Layout preview transforms correct 1280×800, odd source sizes, bounded regions; top/bottom and left/right meaning preserved; no duplicate layout model.
- Player color keyed by identity across reorder/remove/reconnect; card and preview mapping consistent.
- Swapping if implemented swaps order only, no controller/alias/player identity changes; cancellation no mutation.
- Layout selection separate from focus; Automatic resolution visible.
- Join/change/remove cannot assign same controller twice; cap four players; no silent ambiguous assignment.
- Draft server cancel retains previous value; invalid apply rejected; existing LAN semantics.
- Modal opens from card or region, traps focus and restores correct opener; no global Play when modal active.
- Focus fallback after removing a player and responsive reflow.
- Advisory not blocker, true blockers not bypassed. Fixture mode clearly labeled.
- Simulated Play produces fixture state transitions only; no real process effects.
- Missing/long labels and disabled control accessibility where framework can test them.

For unsupported headless scripted features, test pure navigation/state plus manual interaction where possible; distinguish unsatisfied visual or hardware gates from unit tests. Do not fake a test report.

## Acceptance checklist (human review)

- [ ] Original DeckSplit identity; neutral palette; visually polished native Rune app.
- [ ] At 1280×800, pack strip, two player cards, actual layout preview and primary action visible without scrolling.
- [ ] Players and output preview are the dominant visual elements, not technical sections.
- [ ] No gratuitous debug labels, serials/stable IDs, redundant badges, or duplicate controller list in lobby.
- [ ] Selected layout and focus are distinguishable; readable type and targets on the Deck.
- [ ] All previously working M1 controls reachable and meaningful; no fake implementation.
- [ ] Player/preview colors and names consistent across layout changes.
- [ ] One-to-four players tested visually where supported; small viewport reachable.
- [ ] Technical details and warnings accessible, safety semantics preserved.
- [ ] Fixture-only mode and primary simulation label visible. No real launches, device access or user data writes.
- [ ] Before/after screenshots actually inspected; issues fixed or disclosed.
- [ ] Tests executed, exact commands and limitations documented, repo remains buildable.
- [ ] User approval requested before M2.

## Progress report template

Append to existing docs/PROGRESS.md rather than overwrite history:

```markdown
## M1.5 — lobby redesign
- Status: complete for review | partial | blocked
- Commit(s) / Rune pin:
- Baseline build/test commands and results:
- Implemented sections / files:
- Existing actions preserved (and any deviations):
- New tests and actual results:
- Baseline and final screenshot/tree paths (matrix IDs):
- Visual review fixes:
- Real Steam Deck verification: performed with observations | pending
- Known flaws / unsupported Rune API or environment:
- Confirmation: fixture only, no real launches/device masking/Prism edits.
- Next: user review; M2 only after approval.
```

Update existing main roadmap with a short M1.5 entry linking to this directory, and update old UI spec with a note pointing to these redesign docs. Do not replace original M1 historical notes or mark later milestones complete. If an actual blocker prevents a gate, stop at smallest coherent state and report exact next step.
