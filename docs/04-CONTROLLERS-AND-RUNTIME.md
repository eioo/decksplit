# Controller assignments and Linux runtime

## Why reuse PartyDeck

PartyDeck is the proven basis for multiple isolated native Linux games. Its documented stack uses Gamescope for independent nested displays, Bubblewrap for device masking, and KWin/session helpers for tiling. The current DeckSplit avoids PartyDeck's large game data overlay by using a tiny handler launch script and canonical Prism data outside it.

At M0 locate actual source symbols and dependency paths in the **pinned** `ref/partydeck/` tree. See 08. Do not invent file names or assume the code is already a reusable library. Extract only the required logic into maintained code while honoring licenses. Keep changes small, compare known command construction, and validate on real Deck before removing general-purpose components.

### Keep

- SDL/evdev device discovery as actually used by upstream.
- Controller-per-instance input masking and the handling of device nodes.
- Gamescope launch, nested display and slot size selection, SteamOS packaged/patched runtime if necessary.
- Default/automatic display selection falls back to direct Bubblewrap windows without KWin (with a
  logged warning) when `gamescope` is not installed, so Play still works on hosts missing it;
  explicit `--runtime-display gamescope` remains strict and reports the missing dependency.
- KWin/session layout integration, cleanup, and Gaming Mode entrypoint behavior.
- Relevant profile isolation mechanisms only where needed for the runtime; preserve separate Prism roots and real game instances.

### Remove or do not expose

General-purpose game library/handlers editor, arbitrary Proton/Windows/UMU paths, Goldberg Steam emulation, Steam game configuration, game-save overlay for entire Prism distribution, complex generic per-game runtime options. Leave source pieces untouched until validated replacement exists; do not rip tens of modules out in the first commit.

## Controller identity (persistent vs ephemeral)

The critical feature is remembered player assignment based on the physical controller, not list index. SDL instance IDs change on reconnect; SDL GUID often identifies a device class/model and may be identical for two controllers of the same make/revision. See [SDL GUID docs](https://wiki.libsdl.org/SDL3/SDL_GUID), [serial API](https://wiki.libsdl.org/SDL3/SDL_GetGamepadSerial). Confirm upstream SDL version and actual Rust binding API at pinned code.

### Collection

- Use live backend enumeration to obtain event/device changes, name, vendor/product, bus, available serial/unique identity, physical connection path, capabilities and all associated nodes. Depending on actual implementation, use SDL and Linux udev/sysfs/evdev metadata; do not assume every API exists or all devices expose serial.
- Group a physical gamepad's interfaces (gamepad, motion sensors, touchpad, hidraw, etc.) as appropriate for the proven isolation mechanism. Distinguish built-in Deck controller, external controllers, keyboards/mice and virtual or Steam Input devices.
- Current device nodes such as /dev/input/event12 are temporary handles for this connection, not keys to persistent settings.
- Prefer only necessary metadata; store opaque locally hashed identifying evidence instead of raw serial/MAC in user-visible settings/logs. Have a stable salt or deterministic local hashing strategy across restarts. Do not upload device identifiers.

### Matching priority and confidence

1. A verified unique persistent serial / stable physical identity (with bus/vendor/product context), if available and unique across connected controllers.
2. Reliable platform unique ID or Bluetooth identity if actually exposed and stable; don't reconstruct MACs or assume pairing transport always stable.
3. Physical connection path (USB port topology) plus device model, with lower confidence; may change when moved. Use as an explicit remembered port-based fallback only.
4. Model/GUID only is a weak hint. It may suggest a candidate when there is exactly one compatible unassigned device and exactly one candidate, but should ask confirmation if ambiguous or if mapping would override a stronger identity. Never automatically distinguish identical unidentifiable devices by list order.
5. For duplicate/virtual controllers with no reliable key, prompt for a button press and confirm assignment for this session; optionally remember a friendly label/port if reliable. Do not falsely claim fully persistent identification.

The matching algorithm must produce deterministic matching decisions, expose confidence/evidence type (not raw value), and enforce one-to-one assignment. If two devices match same player, both become unresolved; never silently swap or steal a player's identity. Keep absence separate from deletion: reconnect the same identifiable device and restore the mapping. Do not create a new player for every reconnect.

### Hotplug and capture

Monitor add/remove events without filesystem polling per frame. Debounce related interfaces and compare snapshots. If a previously unassigned device appears, display candidate; a user chooses or creates profile, and presses button to identify. Ignore events from already captured devices until eligible. While running, freeze session slot assignments. If device disconnects show status and preserve game/world; initial MVP may require a controlled restart for reassignment. Hot-swapping a live game's device visibility is a separate advanced milestone, not promised.

### Controller fixtures

- Same controller reconnects with different event number: same mapping.
- Two different models reconnect in reversed order: same mapping.
- Two identical models with unique serials: correct mapping.
- Two identical models with no unique identity: no silent automatic swap.
- New USB port: weaker fallback prompts appropriately.
- Two interfaces for one physical controller: only one player slot.
- Device disconnected: inactive, no JVM; reconnect restores.
- Virtual gamepad vs physical: no double slot.
- Invalid duplicate stored binding: surfaced conflict, not shared input.

In the live lobby, pressing **Start** on a connected, currently unowned controller quickly assigns
it to the first player in player order whose status is Unassigned or Disconnected (replacing that
player's stale disconnected binding). Remembered bindings persist through the existing opaque
fingerprint rules; identity-less controllers are assigned for the current session only. Start is a
no-op for an already-owned controller and never hijacks an open modal, assignment capture flow or
active session. Controller input and navigation are ignored while the app window is not focused:
blur resets navigation/repeat state and discards queued input, and focus resumes normal control.

## Runtime contract

Treat the proven PartyDeck build as an oracle, not as perfect security. During source audit identify the path from selected controller + layout to launched process. Record sanitized argument arrays and environment names for **known working** 1/2-player runs, and inspect how Gamescope and Bubblewrap are nested. Reuse exactly the necessary options before optimizing.

For every slot, plan and verify:

- Nested gamescope display dimensions consistent with slot geometry and screen mode; game process inherits correct display and input environment. Do not set DISPLAY arbitrarily or use global F11 hacks.
- Device access limited to assigned controller where possible using the upstream masking strategy, not just SDL hints. Confirm what happens with evdev, js, hidraw, controller sockets and virtual devices actually used by Controlify. Some upstream masks are compatibility isolation, not a complete security sandbox; do not claim stronger guarantees. Do not change global device permissions or require root. Investigate grouping and access with a test helper.
- Shared base/cache location accessible as required, canonical instance-specific mutable storage separate. No whole-Prism overlay. Do not bind one writable Minecraft directory into multiple slots.
- Scoped process lifetime: owned members only, no global pkill. Handle gamescope, sandbox, Python bridge, Prism and Java exit ordering. Keep per-player lock until game truly ends. Recovery on one slot failure.
- Preserve stdin/stdout/err log boundaries; don't collect account tokens, session IDs, secrets, complete unredacted launcher arguments or raw device identifiers. If logging command lines, redact sensitive flags and URLs.
- Steam Gaming Mode launch uses the existing proven launcher strategy (inspect GamingModeLauncher.sh and actual Steam Input configuration). Disable Steam Input for shortcut when required by the working setup; document rather than change global Steam settings.

## Display layouts

Use a pure geometry calculator: input screen pixel bounds, desired active slots, layout choice. Output ordered nonoverlapping integer rectangles with exact screen coverage for supported layouts. 1 uses full viewport. 2 horizontal = top/bottom; 2 vertical = left/right. 4 grid = 2×2. 3 auto may be one large + two small or grid with an unused region; pick only after testing upstream behavior, document clearly. Ensure odd resolutions distribute leftover pixels deterministically. External displays and mixed DPI are post-MVP, no claims until verified.

Tests: 1280×800 -> horizontal 2×1280×400; vertical 2×640×800; grid 4×640×400. Odd dimensions, orientation, no overlap, slot count, rectangle bounds, extreme minimum image size. Game resolution must follow nested virtual display, not outer screen hardcoded. Modern Minecraft 26.1+ exclusive fullscreen was user-confirmed manually; legacy flags and optional window-size fallback remain available. Verify against actual 26.4.1 and at least one older pack.

## Runtime milestone test ladder

1. Reproduce working upstream two-game run without new GUI.
2. Use a harmless test executable showing device list and display resolution per isolated slot; include a controller event indicator (no raw identifiers in released logs). Validate both assigned devices independently.
3. Launch two real Minecraft title screens with legacy bridge, then shared world. Check user aliases, input, fullscreen and shutdown.
4. Test disconnect/reconnect, order reversal, relaunch, one failed slot, cancellation and recovery.
5. Add 3/4-player geometry and performance gates only after 2-player stable.
