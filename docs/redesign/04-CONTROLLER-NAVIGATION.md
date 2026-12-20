# Controller navigation and state contracts

M1.5 is still a fixture milestone. Implement a deterministic navigation layer using existing app actions and Rune focus capabilities. Do not add a global evdev listener, SDL grab, Gamescope, Bubblewrap, actual input masking, SteamOS system keyboard injection or PartyDeck runtime extraction. If M1 already includes safe local gamepad navigation, preserve it, but do not claim new hardware verification. Mere simulated input is not proof of gamepad support.

## Actions

| Intent | Keyboard/mouse | Future controller mapping / fixture equivalent |
|---|---|---|
| Move focus | Arrow keys outside editable text; Tab / Shift+Tab | D-pad or left stick |
| Confirm | Enter / Space as appropriate, click | A |
| Back/cancel | Escape, Close button | B |
| Focus details from card | Activate card | A |
| Add player | Activate join action | A on join action; future unassigned-controller join |
| Select layout | Activate layout option | A |
| Open settings | Activate header action | A |
| Launch simulation | Activate footer primary | A |
| Text editing | Native keyboard/text events | future OSK integration |

Don't bind global Enter to Play. Don't trigger Play from a held assignment input. A Start shortcut is optional only if current verified mappings support it and it never fires inside a modal or when blocked. Show hints for the input mode actually available; e.g. "Tab / arrows · Enter select · Esc back" in M1.5 keyboard mode. For fixture gamepad simulation, A/B hints are allowed when explicitly in that simulation. Do not show actual gamepad support as implemented solely because a fixture has device names.

## Semantic focus structure

Keep stable semantic keys in state and tree:
- settings, pack.change, pack.open_prism
- player.card:<PlayerId>, player.join
- preview.region:<PlayerId>, layout:<LayoutId>
- connection.open, preflight.details, play
- dialog.<kind>.<action>:<optional ID>

Actual IDs may follow existing naming conventions; must be stable across reorder/responsive reflow. Do not use display name, hardware list index, or current cell index as key.

Use Rune-native focus where possible; if framework cannot express directional focus reliably, keep a small testable navigation model, map actions to actual focus/visual state, ensure pointer and keyboard don't fight. One source of truth for active focus. Use actual measured bounds if supported for spatial navigation; otherwise derive a logical adjacency graph from the responsive composition. Never wrap into offscreen/disabled controls unexpectedly. If arrow can move in a text field, prioritize text caret semantics.

### Main screen focus graph

- Header/pack row: left/right among its visible actions, down into nearest column group.
- Left player grid: left/right across cards, up/down between rows/join/connection. Right edge moves to corresponding preview region or nearest layout group. No phantom focus in empty cell.
- Right preview: up/down or left/right according to region adjacency. Left exits toward matching player card where feasible. Down exits to layout options.
- Layout controls: horizontal/vertical by displayed arrangement. Down goes to footer. Left may cross to connection depending actual geometry.
- Footer: Details if present then Play. Up returns to nearest content target.
- Tab logical order: header actions → pack actions → player cards in display order → join → preview regions → layout choices → connection → issue details → Play. Adjust ordering to match actual layout if readability/accessibility improves. Disabled actions skipped; if disabled reason is essential, Details remains focusable.
- Initial focus: selected pack Change if empty pack; join if no players; otherwise Play or first player depending existing M1 behavior. Choose and document one deterministic rule. Never automatically activate action.

If spatial focus is ambiguous, deterministic target choice prioritizes same region/row and smallest distance, then stable tab order. Test in responsive layouts.

## Focus vs selection vs hover

Selection (active pack/layout) is persisted or domain state, focus (where keyboard/controller will act) is transient view state. Mouse hover is separate. A focused layout does not change layout until confirm. A focused preview region may softly highlight corresponding card but not open details or set controller assignment. Focus ring stays outside selected border. A player's accent follows their stable identity, not current focus or position.

## Modal lifecycle

Push modal with opener semantic key and local draft. Move focus to sensible default or cancel/action based on safety; restrict Tab/arrow movement to modal. Escape/B cancels top modal, consumed exactly once, restores opener if still eligible, otherwise nearest surviving semantic neighbor or fallback. Mouse click behind scrim cannot trigger actions. Subview Back returns prior step, not whole app. Cancel/invalid drafts cannot mutate committed state.

Assignment capture, if fixture supports: consume deliberate simulated capture event and suppress navigation from that same event. Ignore held/repeated press; require release/new press for confirm. Only one capture at a time; no automatic ambiguous selection. Future real hotplug events do not belong in this milestone.

## Domain invariants

Maintain existing M1 reducer/action names where sensible. New actions should be pure and tested, e.g. set layout, open/close detail, swap positions, begin/cancel/confirm draft, simulate join/reconnect. Domain does not depend on Rune. Distinguish:
- PlayerId, display name, actual alias.
- Active player list/order from saved profiles.
- Live controller association from remembered binding.
- Layout choice from resolved rectangle set.
- Committed server preference from draft.
- UI focus from selection and active state.

Same controller cannot be assigned twice, same player cannot occupy two slots, max four active, no preference changes on cancel, no alias/controller mutations when swapping, no geometry with overlapping/out-of-bounds slots except intentional visual boundary stroke. Keep established validation. No real I/O.

When fixture removal/hotplug changes focus target: preserve focus on surviving ID, otherwise use next player or join or play if available; never reassign by index. Reordering cannot focus a different person. If player details open and target disappears, show clear message and allow close, or return safely to lobby.

## Test examples

- Focus alternate layout without selection; confirm updates resolved geometry and preview.
- Modal traps focus and Escape returns to exact opener; same event cannot activate underlying Play.
- Reorder two active players: positions reflect swap, colors and bindings remain attached to PlayerId.
- Cancel server draft and controller reassignment: state untouched.
- Remove focused card: focus lands on valid surviving target; adding does not randomly steal focus.
- Invalid server or unresolved assignment blocks appropriate action via existing policy; missing Controlify does not.
- Simulated disconnect/reconnect of remembered controller displays status correctly, not a fabricated live signal.
- Play simulation never starts external processes.

Run with mouse and keyboard on native app if environment permits; headless scripted actions using actual Rune examples when supported. Record real controller mapping pending if not tested.
