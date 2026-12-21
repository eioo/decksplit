# Rune GUI and interaction specification

> **M1.5 update:** The visual, layout, colour and interaction guidance below is the historical M1
> planning spec. The approved M1.5 neutral console-lobby redesign is documented in
> [`docs/redesign/00-REDESIGN-BRIEF.md`](redesign/00-REDESIGN-BRIEF.md) and its linked documents
> (visual system, lobby layout, components, navigation, responsive rules, acceptance matrix). Where
> they conflict, the redesign docs supersede this file. Domain contracts, validation policy,
> fixture-only safety rules and later milestones remain unchanged. M1 history is preserved in
> `docs/PROGRESS.md`.

## Layout direction

Design a clean, original native gaming launcher. The base reference viewport is 1280×800 (Steam Deck). Keep all essential controls reachable on 800×600 and 1280×720; handle 1920×1080 without excessive stretching. Scale according to effective logical viewport and Rune DPI handling, not hardcoded pixels only.

The main screen is a dark, compact lobby with restrained green accent, clear typographic hierarchy, large reachable controls and subtle separation. Use pack icons from installed Prism if available (fallback original simple icon). Do not use proprietary game art, copy existing interfaces or decorate with unnecessary labels. Focus rings must be prominent in Gaming Mode.

```text
┌────────────────────────────────────────────────────────┐
│ DeckSplit                             Settings  Logs    │
│                                                        │
│ Minecraft instance                                     │
│ [ icon  Fabulously Optimized       ▾ ]  [Open Prism]    │
│          Minecraft 26.4.1 · Fabric                     │
│                                                        │
│ Players                             2 connected        │
│ [🎮 Kalle        Steam Deck        Remembered      ▾]  │
│ [🎮 Alina        Xbox Wireless     Remembered      ▾]  │
│ [+ Connect / assign another controller]                │
│                                                        │
│ Layout                                                 │
│ [Top / bottom] [Left / right] [Automatic]               │
│                                                        │
│ Server                                                 │
│ [Manual LAN / 192.168.x.x:25565] [Edit]                  │
│ [16:9 or current slot preview, optional info]          │
│                                                        │
│ [Nonblocking warnings only if relevant]                 │
│ [                  PLAY MINECRAFT                   ]  │
│  A Select   B Back   X Refresh                          │
└────────────────────────────────────────────────────────┘
```

A two-column responsive layout may work better on wide displays: pack/layout/server left and player cards right, bottom Play action sticky. At 1280×800 the entire primary action flow must fit without horizontal scrolling. For a fourth player, compact rows or vertical scroll with focus auto-scroll while Play stays reachable. Use original icons and simple schematic layout diagrams, not images of other launchers.

## Screen states

**Setup/diagnostics:** missing Prism executable, missing Gamescope/Bubblewrap, no base instances; show correct location and actions Open Prism / Install Prism / Repair / Show log (catalog auto-watches for changes). Explain required one-time preparation without claiming byte-level readiness when unknown. No forced system package installation.

**Pack picker:** list base instance names with icon and version; search optional; duplicates display stable distinguishing ID; never infer identity from display name. Distinguish invalid pack from missing recommended controller mod. Generated player instances not listed as bases.

**Player cards:** current assigned player, live hardware name, optional controller icon, connected/remembered status; replace/rename/unassign actions. Never reveal raw serial/MAC in normal UI. Use stable IDs as element keys; reordering/connection events must not incorrectly preserve focus on a different row. Add player, select existing, press a button to identify, optional friendly label. Duplicate detection with a clear warning.

**Assignment modal:** only one active capture at a time; instruct "Press any button on the controller for Kalle"; accept a deliberate new press (ignore held button / launch navigation press); show result and Confirm/Cancel. Make cancel possible via another controller or keyboard. Capture mode must not trigger normal lobby navigation on the same event. Timeout and cancel return focus to previous control.

**Layout picker:** simple tile previews; 2 horizontal means top/bottom, 2 vertical means left/right. For 3 players offer automatic layout or specific options only when actual runtime supports them. Describe choices in text so UI isn't icon-only. Disable unsupported choices with reason.

**Server picker:** manual LAN, configured recent endpoint; optional direct endpoint field, validation; no forced connection. Local server generation not part of gameplay screen; advanced tooling accessible separately when implemented.

**Preflight:** list actionable hard blockers and optional warnings; a missing Controlify recommendation never blocks Play. Keep a summary compact. Check actual player mods after sync. Report startup readiness/progress per active slot.

**Launching / in-session:** show states such as Preparing instance, Synchronizing mods, Starting display, Starting Minecraft, Running, Failed, Exited. Do not claim Minecraft is ready simply because Prism process started. May show indeterminate progress; no invented percentage. Provide cancel/stop session with graceful cleanup. In Gaming Mode do not steal focus or inject lobby events into games.

**Session ended:** recover to lobby, retain settings. Failures provide log location and retry action, avoid dead-end modal. If one slot fails, preserve running slots when safe, offer stop all or retry affected slot only after lifecycle supports it.

**Settings:** root location, default/profile override editor or open file, global/fullscreen mode, instance mode, diagnostics, optional server tools. No giant eframe-style handler editor. Use keyboard/mouse for advanced text when necessary; support on-screen keyboard where Rune/SteamOS integration permits, without promising unavailable API.

## Navigation rules

- D-pad and left stick (deadzone, debounce, held-repeat) select neighboring actionable elements. A/confirm, B/back, X/refresh contextually, Start/Play optional; provide on-screen hints.
- Mouse, touch and keyboard Tab/Shift+Tab/Enter/Escape are alternatives. Focus and selection are distinct. Hotplug while a modal is open must not move focus into background controls.
- Rune is pre-release; verify focus/key/event mechanisms and headless flags in local examples. Controller input can be interpreted in app state independently of Rune, then mapped to navigation actions, not fake global keyboard events.
- Use stable semantic IDs (e.g. `pack-picker`, `player:<uuid>`, `play`) and accessibility labels/roles supported by pinned Rune.
- Every disabled button includes a reason via adjacent status, not hover-only tooltip; no red/green-only encoding.
- Avoid constant animation or rendering when idle. UI remains responsive while filesystem, device enumeration, process preparation, network and JSON sync run on workers. Defer I/O until after first frame where API supports it.

## Visual tokens (initial design choices)

- Background near #101512, surfaces near #19221c, elevated #222d25; text #f0f3f0, muted #9daea2.
- Main green #36a269, focus high-contrast #8ee6a9, warning amber #f2bf6a, destructive soft red #ef7777. Verify contrast rather than assume.
- 8 px spacing scale, 12–16 px corners, restrained separators, no gradients required.
- Default lobby font ~18–20 logical px, headings 24–30, supporting text 14–16; gamepad targets ideally 48 logical px or larger. Scale for small logical viewport. No important text clipped.
- Use Rune text/layout/shapes and platform accessibility; no unnecessary browser/Electron embed.

## Rune-specific verification

Read `ref/rune/README.md`, `AGENTS.md`, `ARCHITECTURE.md`, `crates/rune/README.md`, `examples/hello` and nearby examples at the pinned revision. Follow the local build/dependency contract; do not hallucinate component names. Use Rune's own headless screenshot, element-tree and scripted-input tools as the primary visual test. Record exact working commands in docs/BUILD.md. Verify screenshots at 1280×800, 1280×720, 800×600 for empty/setup, two and four players, ambiguous controller, warning and launch failure. Inspect actual rendered images, then fix clipping, focus and sizing.
