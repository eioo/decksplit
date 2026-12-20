# Main lobby composition

## 1. Canonical screen

At the default 1280×800 logical viewport the full lobby fits in one screen without scrolling for the normal 1–4 player fixtures. The screenshot should be a thoughtfully designed console launcher, preserving breathing space without a large inactive lower half.

The following is an original design reference, not a pixel-perfect rendering or a specific Rune layout API.

```text
┌──────────────────────────────────────────────────────────────────────────────┐
│  ▥ DeckSplit        Fixture mode                                  ⚙ Settings │
│                                                                              │
│  ┌────────────────────────────────────────────────────────────────────────┐  │
│  │ [icon] Fabulously Optimized                        Open Prism   Change ▾│  │
│  │        Minecraft 26.4.1 · Fabric                                        │  │
│  └────────────────────────────────────────────────────────────────────────┘  │
│                                                                              │
│  Local multiplayer       2 players          Your split screen                 │
│  ┌─────────────────┐ ┌─────────────────┐    ╔═════════════════════════════╗  │
│  │ PLAYER 1     ✓  │ │ PLAYER 2     ✓  │    ║                             ║  │
│  │                 │ │                 │    ║          1  Kalle           ║  │
│  │       (K)       │ │       (A)       │    ║     Steam Deck Controller   ║  │
│  │      Kalle      │ │      Alina      │    ╠═════════════════════════════╣  │
│  │ 🎮 Steam Deck   │ │ 🎮 Xbox Wireless│    ║                             ║  │
│  │    Connected    │ │    Connected    │    ║          2  Alina           ║  │
│  └─────────────────┘ └─────────────────┘    ║      Xbox Wireless          ║  │
│  [ + Add player ]  1 controller available   ╚═════════════════════════════╝  │
│                                             [ Top / bottom ][ Left / right ] │
│  Multiplayer                                [ Automatic (resolved)       ]  │
│  [ ◉ Local network                                     ▾ ]                   │
│                                                                              │
│  ──────────────────────────────────────────────────────────────────────────  │
│  ✓ Ready to simulate                         [ ▶ Simulate Minecraft       ] │
│  2 players · Top / bottom                                                     │
│  A Select   B Back                      (only relevant input-mode hints)     │
└──────────────────────────────────────────────────────────────────────────────┘
```

All player cards and layout preview regions are interactive. The whole player card acts as a details/assignment opener; there are no permanent Change/Remove micro-buttons. The pack row has separate actions, no nested click targets. The preview has genuine proportions; title is not a decorative header above a meaningless rectangle. Players and region order derive from the same authoritative slot list.

Use "Top / bottom" and "Left / right" as the main human-readable choices; preserve existing stored enum meanings (horizontal = top/bottom in the initial brief). If including words Horizontal/Vertical, use a parenthetical in details only. Do not invert the layout semantics.

## 2. Reference dimension budget

All units below are logical px. Sizes are target constraints, not mandatory fixed coordinates or absolute positioning. At 1280×800 with default font scale:

| Area | Target geometry |
|---|---|
| Window content | x 32..1248; y 24..776 |
| Header | y 24..72, 48 high; wordmark left, fixture indicator near wordmark, Settings right |
| Pack strip | y 88..176, 88 high; full content width |
| Main | y 200..664, 464 high; x 32..728 left (696), x 752..1248 right (496) |
| Section headings | 28 high, followed by 12px gap |
| Player cards (2 players) | 2 equally wide cards (342 each with 12 gap), target 228–244 high |
| Join/availability strip | 48 high; gap 12 below cards |
| Multiplayer row | 52 high + short label if needed; anchored near main lower edge |
| Preview | x ≈752..1248; screen content max 472×295 for 16:10, centered in frame (12 padding); size to fit available width AND height |
| Layout controls | Below preview, gap 12; target 48–52 high, use one row of three icon+text controls when they fit; otherwise wrap (reference sketch shows optional wrap) |
| Footer | top divider y≈688; y 700..756 primary content, remaining hint space if needed |
| Primary button | 256–288 wide × 56–60 high, bottom right; Play only dominant filled button |

This budget leaves a small amount of slack, not blank filler panels. In the actual layout prefer flow/constraints: root vertical stack, header and pack intrinsic height, main flex fills remaining height, sticky footer. Main 58/42 width split inside available content minus gap. For players use a two-column grid; for screen preview use aspect-preserving contain; for server use one row. Allow a compact mode before allowing content to overflow. Do not absolutely position labels using screenshot coordinates.

At 1280×800 four players use two rows of compact cards (136–154 high each, gap 12), then server row, no extra join row if all four slots occupied. With three players the fourth grid cell is an Add player target, not a fake disconnected fourth player. With zero or one, show concise empty/join tile and use the space for a relaxed card layout. See responsive spec.

## 3. Hierarchy and information budget

**Header:** DeckSplit icon/wordmark using existing app identity, no subtitle. A single amber "Fixture mode" indicator is appropriate during development; one tooltip/details sentence explains no launch or input masking. Settings opens a menu with existing Logs and About items; do not lose accessibility to them. No unnecessary banner.

**Pack strip:** one pack icon, title, version/loader, Change button, Open Prism action (simulation-only in M1.5 if previously stubbed). Stable ID only in pack picker disambiguation/details. No "Fixture catalog" badge on the pack.

**Left:** players are primary. A player card shows position number, one avatar, display name, friendly controller and connected/needs attention status. The header count reflects active players, not all controllers. A join action is prominent when available. Available devices count or one concise label below; detailed list in assignment/join dialog. Avoid simultaneously listing an identical controller in player card and available list.

**Right:** preview of the entire output viewport, known from fixture or current layout model. At reference 16:10, use 16:10 content geometry regardless of outer frame. Each occupied region fills its correct share, tinted by player, includes name and position; empty region is labeled empty if meaningful. Add small controller label only in enough space; never squeeze the geometry. Layout buttons grouped directly under preview. Selected option has check or equivalent. Automatic states resolve to the actual geometry and have a concise resolved label (e.g. "Automatic · Top / bottom") without another status box.

**Server:** main row shows "Local network" or the configured endpoint and a dropdown/chevron. No blank text box permanently occupying the page. A dialog offers LAN / dedicated server. Remember existing state semantics, do not edit real server lists.

**Footer:** fixed in layout, not absolute overlay on content. Show readiness, or top blocking reason with a Details action if necessary. Secondary warning shown only if relevant. Technical issues appear in a dialogue, not green Preflight panel. In fixture mode primary action reads "Simulate Minecraft" and top mode indicator remains visible; normal future text "Play Minecraft". No real launch. If current M1 already has another clearly simulated label, preserve equivalent safety. Button remains reachable with scroll and focus.

## 4. One data source for preview and lobby

Use actual existing pure layout functions and stable IDs. Do not implement a second geometry engine just for GUI. For a known source canvas (W,H), fit within available (Aw,Ah) by s=min(Aw/W,Ah/H), centered origin; convert each validated rectangle (x,y,w,h) to displayed coordinates. Draw gutters as a thin overlay/edge, not by resizing all regions independently. Adjacent boundaries should align; use shared computed edges to avoid pixel gaps. Use exact domain units, not assumed display dimensions if model has different output. In fixture mode clearly use configured output reference, not guessed monitor size.

Do not turn unsupported layout geometry into a selectable promise. Use the current M1 layout enum and its validated options, including Automatic. Do not introduce new 3-player runtime claims. M7 remains real multi-player support.

## 5. What makes this hybrid

Player cards answer **who**, preview answers **where**. They have distinct jobs and share identity/color/selection. Selecting a preview region opens the same player details as selecting their card; a clearly labeled Swap position action lets a user choose another active occupied region. Swapping changes order/geometry mapping, never controller membership or alias. If current model cannot safely reorder, implement a pure fixture action with tests, not mutation of backend/player identity; if no legal mapping, show why and document it.

Avoid duplicated labels: the card shows full controller/status; preview may use short name only. The preview and left cards should feel like one composition, not two boxed information dashboards.
