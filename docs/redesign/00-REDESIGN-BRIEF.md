# DeckSplit M1.5 — lobby redesign

**Status:** approved design direction, implemented in M1.5 for user review (see `docs/PROGRESS.md`).  
**Audience:** coding agent working on the existing Rune application.  
**Primary device:** Steam Deck, 1280×800 logical reference viewport.  
**Predecessor:** M1 fixture lobby. **Successor:** M2 read-only Prism catalog.

## 1. Why this milestone exists

The actual M1 screenshot showed a functioning dark-green configuration dashboard: two equally weighted columns, boxed Instance/Layout/Server/Players/Preflight sections, internal stable IDs and serial descriptions, tiny status badges, repeated simulation notices, a largely empty lower half and a bottom-right launch button.

The user approved a hybrid of two concepts:

- **Multiplayer lobby:** players and their controllers are the central social interaction.
- **Split-screen canvas:** a live schematic of the output display, with player-colored regions and selectable player positions.

DeckSplit should feel like a native console multiplayer launcher, not a developer tool. Do not copy the interface of Steam, Prism, PartyDeck or another proprietary product. This is an original design tailored to our workflow.

## 2. Scope and precedence

M1.5 is a presentation and interaction refactor of the existing **working M1 implementation**, not a new app and not M2. Existing source and tests are authoritative for actual Rune APIs, current fixture behavior and domain contracts. These redesign docs supersede the **visual and interaction** guidance in `docs/02-UI-UX.md` where they conflict. The product, architecture, reference audit and later milestones remain in force.

Read these files in order:

1. [Visual design system](01-VISUAL-DESIGN-SYSTEM.md)
2. [Lobby layout](02-LOBBY-LAYOUT.md)
3. [Component specifications](03-COMPONENT-SPECIFICATIONS.md)
4. [Controller navigation and state](04-CONTROLLER-NAVIGATION.md)
5. [Responsive layouts](05-RESPONSIVE-LAYOUTS.md)
6. [Implementation and acceptance](06-IMPLEMENTATION-PLAN.md)
7. [Starting prompt](07-STARTING-PROMPT.md)

Read existing `docs/BUILD.md`, `docs/PROGRESS.md`, `docs/02-UI-UX.md`, `docs/03-ARCHITECTURE.md` and M1/M2 in `docs/06-IMPLEMENTATION-PLAN.md`. These files may have evolved; inspect what is present. Use the existing pinned Rune checkout and local examples under `ref/rune/`. Treat all `ref/` trees as read-only. This handoff is not a request to modify PartyDeck or the legacy backend.

## 3. User journey

1. Open DeckSplit; last selected pack is visible if already part of M1's fixture state.
2. See player cards with names, controller names, and readiness; remembered assignments are shown as ordinary connected cards, not an engineering report.
3. See the same players in the adjacent output preview. Select a layout, inspect a region, optionally swap positions using an explicit action.
4. Choose LAN (default) or enter an optional server address in a focused dialog.
5. Press Play; in M1.5 this **only simulates** a session and says so clearly.

The future real-hardware flow is that a returning controller reconnects to its remembered player; an unfamiliar controller can join via deliberate button press. M1.5 cannot claim this physical behavior has been implemented. Use fixture actions to demonstrate it, and retain the M3 boundary.

## 4. Design principles

- Players first, output geometry second, pack and connection third, diagnostics last.
- One main window, one main screen, one clearly dominant Play action.
- A restrained neutral dark palette; a mint action accent and separate recognizable per-player colors.
- Real installed pack icons only when the catalog supplies them. In M1 use the existing fixture icon or a simple original fallback. No downloaded game artwork, promotional banners or fictional pack metadata.
- Show a label only when it informs or enables an action. No permanent panel explaining an internal implementation detail.
- Generous hit areas and visible focus beat dense controls.
- Preserve actual data and safety. The presentation may hide IDs but must not identify entities by labels; a duplicate pack name must remain distinguishable in the picker.
- Actions must be functional in the fixture state: no pretend widgets or disabled controls without a reason.
- Keep the interface responsive without decorative perpetual animation.
- No live data, device capture, input masking, process launches, filesystem changes outside fixture/test roots, account edits, backend changes or real server requests in this milestone.

## 5. Main surface vs details

| Main lobby | On demand |
|---|---|
| Pack name and version, change pack | Stable ID, path, loader metadata, duplicate names |
| Player name, friendly controller, readiness | Alias, assignment evidence, serial redacted, unassign/reassign |
| Current output layout and player positions | Exact geometry if needed for troubleshooting |
| LAN/server choice | Server input and validation |
| One-line readiness / relevant issue | Full preflight, technical diagnostics, logs |
| One visible fixture indicator + simulated action | Fixture catalog tools and simulated hotplug |
| Settings icon/label | Settings, About, logs, advanced tools |

A missing Controlify recommendation remains non-blocking. Do not remove any M1 warning data. Show a short relevant issue, with a details action; the duplicate-name notice in the screenshot is a diagnostic if a stable ID has already unambiguously resolved it. A genuine ambiguous pack selection must block until resolved.

## 6. Milestone deliverables

- Existing Rune app refactored, rendered and tested.
- Shared design tokens, focused reusable widgets, deterministic fixture state kept intact.
- Screenshots before and after at the requested logical viewports and state matrix.
- Keyboard/mouse and simulated controller navigation verified; real gamepad handling only if it was already implemented and safely testable.
- Updated build/progress documentation, including precise test commands and unresolved limitations.
- Stop after M1.5 for user review. Do not start M2.

The user supplied a screenshot, not the current M1 repository or the pinned Rune source in this handoff. Dimensions, palette and proposed components below are design decisions to implement and verify against local code; they are not claims about existing Rune APIs or a rendered native window.
