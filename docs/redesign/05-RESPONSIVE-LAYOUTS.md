# Responsive layout and device states

Use effective logical viewport and Rune's actual DPI/text measurement. Test at window sizes, not just output screenshots resized after rendering. For Steam Deck, prioritize 1280×800. Use breakpoints as design guidance; actual layout can use intrinsic measurement and report any adjustments.

## Viewport matrix

| Mode | Effective logical size | Design |
|---|---|---|
| Comfortable | ≥1200 wide, ≥750 high | Reference hybrid: two columns, full pack strip, sticky footer, roomy player cards |
| Wide compact | ≥1000 wide and ≥600 high, but less height/width than comfortable | Margin 20–24, gap 16, compact cards, preview bounded by remaining height; footer 52–56 |
| Narrow | <1000 wide, e.g. 800×600 | Single-column content, pack → players → preview/layout → connection, one vertical scroll area, footer always reachable |
| Larger desktop | e.g. 1920×1080 | Center content with max width roughly 1480–1560; scale density moderately, don't stretch cards across whole monitor |

At 1280×720 preserve two columns for all normal two-player cases; reduce vertical card padding, avatar/preview height and main gaps rather than body text readability. Four players should fit if feasible without violating target size. If needed, allow vertical content scrolling, not horizontal clipping or hidden actions. Use one main scroll container, keep header/footer reachable and auto-scroll focused controls into view where supported. Don't let a nested independently scrolling player list trap focus.

At 800×600, use 16px margins and 12px gaps. Header and pack may compact, main scroll vertically, 2-column player cards if each can maintain readable content; otherwise one column. Preview always preserves aspect and fits width, optionally max-height around 220px. Layout labels wrap or stack cleanly. Sticky footer primary width can shrink only if wording remains clear; if necessary stack status and button, or put button full width. Avoid footer overlay touching last server row: reserve its height in layout flow. Dialog max-height within viewport, scroll body only.

### Player counts

| Count | Player area | Preview |
|---|---|---|
| 0 | Meaningful empty area with single Add player action, no fake player cards | Empty screen + useful instruction; Play blocked |
| 1 | One comfortable card plus join affordance, no dummy assigned player | Full canvas for player 1 (if existing model supports) |
| 2 | Two spacious equal cards; compact join strip beneath | Actual selected top/bottom or left/right / auto resolved |
| 3 | Compact two-by-two grid with three cards + Add player tile | Real geometry from available M1 automatic/other options |
| 4 | Four compact equal cards; no Add affordance | Actual allowed layout, typically grid only if existing model supports it |

Connected vs active vs available counts must not be conflated. The same color and display name appear for a given player in every mode. A disconnected but active fixture player remains represented, with status. Preview does not silently delete their slot. Actual policy for starting with disconnected players remains existing validation.

### Long content / error handling

Test:
- pack name 60+ characters, version metadata missing, duplicate names;
- long player and controller names, Unicode/graphemes, missing avatar/icon;
- 4 active players with one disconnected;
- no available controllers, 3 available unassigned, ambiguous controller;
- invalid server draft, long server string and retained valid server;
- advisory warning vs blocking error;
- narrow window, 125%/150% logical/text scale if current framework permits;
- menu/dialog open with focused last item.

Keep primary action text untruncated and important issue reason readable, at most one concise main issue + Details. Wrap long message in dialog. Use stable IDs and full details/accessibility text for truncated labels. No horizontal scrollbar at targets. Don't shrink everything via a uniform transform that makes readable text microscopic. If text cannot fit, use real scroll/reflow or shorter equivalent labels. Ensure focus rings are not clipped at screen edges.

### Preview geometry

Geometry reflects configured source output canvas, not UI current width. For M1 default source 1280×800 if existing fixture specifies it. At wide/narrow viewports, the preview is a scaled representation. Do not change actual simulated session resolution when window resizes unless existing state explicitly does so. For external monitor aspect fixture, fit full canvas with neutral letterbox only within preview, never distort. For two players top/bottom at 1280×800 each region is 1280×400; left/right is 640×800. Preserve domain rounding for odd source dimensions. For three/four use exact domain geometry, not an assumed equal grid.

### Visual review procedure

Render native screenshots at exact supported requested sizes, using pinned Rune tools. Inspect at full size and as scaled thumbnail (simulates couch viewing). Check font sizes, actual hit areas/element tree, selected/focused contrast, no intersecting text, no invisible labels, no empty "dashboard" panels. Test navigating to last item in scroll and footer. Record limitations honestly if headless tool doesn't support a viewport or font scale.
