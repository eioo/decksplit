# Component specifications

Build around the current Rune app, not an imaginary component library. Names below describe responsibility; map to existing Rust modules/types. Reuse state and commands; introduce small view helpers where they reduce duplication. Components should not perform filesystem I/O, controller enumeration or launch operations directly.

## App shell and header

- Root owns viewport layout, theme, modal layer, focus routing and footer.
- Wordmark plus original icon (reuse existing); remove redundant subtitle.
- Fixture indicator visible at all times in fixture builds. It may also be in session view. Click/keyboard activation of indicator optional only if it opens a useful explanation; otherwise static text.
- Settings entry is a 48px-ish action with icon and label when space permits. Menu exposes Settings, Logs, About, fixture tools if available. Preserve existing behavior; if a feature is a stub, state "Not available in simulation" or disable with reason, with no side effect. Do not remove existing actions to make screenshot cleaner.

## Pack strip and picker

Rest state: 56–60px icon, name and version/loader, separate Change and Open Prism actions; pack metadata in two text lines, no stable ID. A missing pack instead shows "Choose a modpack" with meaningful empty message and picker action. Missing metadata omitted or labeled unknown; never invent version.

Picker: modal or dedicated overlay with heading "Choose a modpack", existing fixture list, icon, name/version, selection indication. If duplicates exist, show a secondary distinguishing ID or relative path; selection still uses stable BasePackId. Use existing catalog sort/filter if present. Searching is optional unless already implemented; don't add fake text input. A selected item is not applied until confirm or explicit select action (preserve existing semantics). Cancel preserves selection. Return focus to Change.

Loading/error states are fixture-only, not an M2 scanner. Do not fake real Prism actions. If Open Prism is a simulation, its interaction displays that fact rather than launching a process.

## Player card

An entire card is one main target (no nested button that competes for focus). Optional separate action on details view. Comfortable rendering:
- Position label "Player 1" and connected/issue icon with accessible name.
- Avatar monogram, centered on card or aligned left in compact mode.
- Display name (larger type).
- Friendly controller name. No duplicate "Alias Kalle" if same as display name.
- State word: Connected, Waiting for controller, Needs assignment, Confirm controller, or Disconnected. Only represent "Remembered" when meaningful, e.g. details or after reconnect.
- Small accent strip/avatar identifies player. Preview uses same accent.
- Clicking/confirming opens player details, keyboard/gamepad focus is visibly distinct from selected layout/swap state.

Compact rendering at 3–4 active players: avatar left, name and status right, controller name below; position label above or alongside avatar. Use space for content not oversized empty area. Keep 44+ hit target. Truncate exceptionally long names with accessible full name or details; avoid wrapping into unrelated card. Don't show raw hardware IDs in lobby.

### Player details dialog

- Title: display name and output position; friendly controller and state.
- Change controller / Assign controller (only if relevant).
- Swap screen position (only when at least 2 occupied swappable slots; otherwise hide or explain).
- Remove from lobby or Unassign controller, with explicit distinction: removal from active session does not delete persistent profile/binding/worlds. Match M1 semantics, do not implement destructive profile removal.
- Existing rename/alias action if present; never silently change Minecraft identity.
- Close/back. No external process, account creation or real data writes.

If a swap is implemented, choose a second occupied region or a listed player, show names/positions before confirm, and preserve controller-to-player mapping. Cancel restores original order. Focus returns to same player's card even if their position number changes. If source layout constraints make swap unsupported, explicitly report this rather than misleading controls.

## Join/assignment

One join affordance: if 2 active with one unused fixture controller, show "Add player" and "1 controller available". If no unused controller, allow opening a useful waiting/add dialog only if meaningful, not a dead button. If four active, omit Add, optionally show "4 players" in heading.

- In fixture mode, join is a real action on simulated state: choose an unassigned fixture controller and an existing/new fixture player from the supported workflow. Keep current validation and uniqueness. Use existing fixture simulation commands for hotplug. If adding a fixture player is supported without a controller, represent waiting/unassigned state honestly.
- For future physical input, copy can become "Press A on a controller to join" only when a real capture implementation is available. In M1.5 use "Add player" or explicitly "Simulate join"; no pretend listening to devices.
- Assignment capture dialog only if current fixture can simulate it: show who and intended operation; confirm/cancel; explain ambiguity, do not choose first identical controller. Device identifiers can be redacted advanced details. If assigned controller disconnects, preserve player identity and pending state.
- Exclude controllers already assigned to other active players unless explicit reassign action with consequence. No silent stealing; preserve one-to-one mapping.

An unassigned controller list belongs in the picker/dialog, with count on main lobby. Existing fixture test tools can provide named devices/hotplug events via Settings; do not hide them from tests.

## Screen preview and layout choice

Preview properties: source canvas, ordered slot rectangles keyed by player ID, per-player tint/name/friendly device, chosen and focused states. Reuse pure domain geometry. Draw actual aspect-preserved display rectangle with dark bezel, thin lines. Each region is one actionable target; if a region is too small for controller name, omit it then reduce name to ellipsis, keep position and accessible full label.

Region focus maps to matching card visual highlight without moving keyboard focus or committing selection. Activating region opens player details or selects swap target in explicit swap mode. One player means full screen. A player with missing controller stays visible if still active; mark needs assignment. If no active players, show a neutral display silhouette and "Add a player" instruction, no fake 2 slots.

Controls: icon mini-diagram + human-readable text for existing available layouts. Selected check/outline; focus separate. For automatic, show resolved layout once (control subtitle or next to group, not repeated in footer if unnecessary). Unsupported option absent or disabled with reason. Layout selection must update preview and actual state atomically; cannot show one and launch another.

## Connection picker

Single lobby row: "Local network" / "Server: <configured host[:port]>" or equivalent. Click opens dialog with LAN and server choice. LAN means leave server override unset, not automatic LAN connection or real host start. Existing endpoint parser/validation remains authoritative, preserve IPv6 behavior if already supported; do not forge valid addresses. Apply/Cancel. Editing a draft does not change primary state until apply; invalid draft shows actionable message and disables Apply. For text entry, use Rune's actual keyboard handling, not a fake OSK. Hardware controller text entry/SteamOS OSK integration remains pending unless already implemented. Long address can truncate in row, full in dialog. No network request.

## Readiness, warning and simulation lifecycle

Preflight is a presentation of existing validation, not a new independent policy. Show one most actionable issue in footer; optional Details opens ordered blocker/warning list. All blocking conditions remain in force. Missing Controlify is advisory. Already-resolved duplicate names can be available in diagnostics instead of an alarming footer warning. Do not suppress unresolved ambiguity. Details expose stable IDs in context, never raw account secrets.

Footer default: check icon, "Ready to simulate"; supporting count/layout only if useful. Play disabled with reason if validation blocks. Nonblocking warning permits simulation and Details remains reachable. In a normal fixture pass, show simulated preparing/session/ended states already supported by M1. Clearly say no actual game was launched. Retry/Back returns to lobby and retains pack/player/layout/server choices; no child process. Do not invent progress percentages.

## Dialog shell

Shared dialog shell for picker, details, join, connection, logs/settings, issue details. On reference viewport 480–640px width, padding 24, title and close/back, body scroll if necessary, anchored actions. Scrim or supported equivalent; background disabled from pointer and focus. On small mode use near-full available width. Enter activates focused item; never global Play while modal open. Escape/B closes/cancels top modal and restores logical opener focus. Status/error text within dialog. No stacked modal chains where one state machine with subview suffices.

## Accessibility and semantics

Provide accessible labels/role/selection/disabled state using the pinned framework capabilities; if missing, preserve keyboard state and document limitations. A region label can read "Player 2, Alina, Xbox Wireless, connected, bottom region"; do not announce raw ID. Status changes should not steal focus. Every displayed heading, action and warning is useful. Buttons have one operation. Ensure friendly names are real from fixture data.
