# Visual design system

## Target aesthetic

Neutral charcoal shell, soft contrast between surfaces, readable off-white type, compact header, spacious player cards. Use color on player identity, connection state, current selection and primary action. Do not tint the entire UI green. No excessive outlines, nested boxes, shiny gradients, shadows or "admin dashboard" styling.

### Color tokens (sRGB)

Use an application-owned theme module, adapting it to the existing Rune API. Centralize tokens; do not scatter hex values in views. These are seed values, not a claim that every possible pairing passes contrast.

| Token | Value | Use |
|---|---|---|
| canvas | #141619 | Main window |
| surface | #202328 | Player cards, dialog backdrop child surfaces |
| surface_raised | #292D33 | Pack row, menus and active interactive surface |
| surface_hover | #32373F | Mouse hover |
| surface_pressed | #353D43 | Press feedback |
| preview_frame | #0C0E11 | Screen bezel and region separators |
| border_subtle | #343941 | Unselected interactive borders only if needed |
| separator | #34373D | Footer and compact list separations |
| text_primary | #F2F3F5 | Names, titles, essential labels |
| text_secondary | #BBC1C9 | Metadata / controller name |
| text_muted | #959DA8 | Optional caption, not primary status |
| text_disabled | #89919B | Disabled widget + text reason |
| action | #A2E3B2 | Main Play button, selected action fill where appropriate |
| action_hover | #B9EEC5 | Primary hover |
| on_action | #142D1D | Text and icon on primary action |
| selection_border | #7FB88D | Chosen layout or currently selected entry |
| focus | #F6DC99 | Keyboard/gamepad focus outer ring |
| success | #A2DBAB | Ready, connected |
| warning | #F3C579 | Actionable nonblocking issue, fixture indicator |
| error | #F5A2A5 | Blocking issue, failed state |
| menu_scrim | #000000 at ~58% | Behind modal; use framework support |

Contrast goals: normal text at least 4.5:1 against its actual composited background, larger text at least 3:1. Focus ring, icon-only controls and meaningful outlines should remain distinguishable at 3:1 against neighboring surfaces. Check actual pairs (including opacity and color variants), and adjust seed tokens if needed. No reliance on red/green alone. Readiness is always a word or explicit icon + word. Do not dim whole disconnected cards so their text becomes hard to read.

### Player identity colors

Keep the accent in a stable presentation assignment for the current lobby. If a player changes screen position, their color travels with them. Use a stable key (PlayerId), not their current row index. Re-use a released color only when its old owner is removed; do not recolor surviving players on hotplug. If M1 has no persisted palette, session-local mapping is sufficient; do not add a preference migration.

| Color | Accent | Tinted panel | Avatar backing |
|---|---|---|---|
| Blue | #80B8ED | #223545 | #364D63 |
| Violet | #BE9DE8 | #352B42 | #4E3D60 |
| Amber | #E5B577 | #3C3024 | #5B4832 |
| Teal | #83C9AA | #243A34 | #35554A |

Use tint for avatar/preview region, subtle accent for player card strip or top edge, and near-white primary text. Do not fill every card entirely with saturated color. Avoid confusing teal player identity with primary Play: Play is larger, filled mint and explicitly labeled. Color never substitutes for the name and position number.

## Typography

Use the existing pinned Rune font mechanism and an already available clean sans-serif. Prefer a legible humanist or neutral sans with clear numerals. Do not download fonts at runtime or bundle fonts without checking redistribution licensing. Use original letter monograms for fallback avatars, with grapheme-safe truncation. Inspect actual font rendering on Linux; do not invent font names or APIs.

Logical px typography (reference 1280×800; adapt to effective logical viewport):

| Role | Size / line height | Weight |
|---|---|---|
| App wordmark | 27 / 32 | semibold |
| Section title | 22 / 28 | semibold |
| Pack title | 22 / 28 | semibold |
| Player display name | 26 / 32 | semibold |
| Preview player name | 17–20 / 24 | semibold |
| Primary button | 20 / 24 | semibold |
| Standard interactive label | 17 / 23 | medium or normal |
| Controller name / secondary | 16 / 22 | normal |
| Caption / footer hint | 14 / 20 | normal |
| Dialog title | 24 / 30 | semibold |

Use no smaller than 14 logical px for important text even in compact modes. Avoid every word uppercase. Numerical dimensions may be in a tooltip/details panel; preview labels should remain legible. Never use 10–12px debug-style badges for normal UX. Use ellipsis only on long metadata, never on a critical instruction or main button. Give long names a details route. No font weight invented if framework does not support it; use size and contrast.

## Spacing and geometry

Use a 4px base, common gaps 8 / 12 / 16 / 20 / 24 / 32. Reference page margin 32, column gap 24, card gap 12–16, card padding 16–20, primary control height 52–60. Neutral outer cards radius 12; pack row radius 14; buttons radius 10; pills only where status genuinely needs one. Avatar circular or soft rounded square, 48–56px comfortable mode, 32–40px compact. Preview screen outer radius 12, each inner region 4–6 (do not create fake thick gutters or distorted geometry).

- Target actionable areas ≥48×48 at reference viewport; compact minimum 44 for controls when unavoidable.
- Icon glyph size 20–24, separate from hit area; pack icon 56–60.
- Prefer one strong separator between footer and content; no borders around every section.
- Dense cards may have one low-contrast edge; selected item has accent border; focused element gets an outer high-contrast ring. Reserve space or draw overlay so focus never shifts layout.
- Do not use rounded rectangles within rounded rectangles at every hierarchy.

## Control states

| State | Visual treatment |
|---|---|
| Rest | Neutral fill and readable label |
| Hover | Slightly lighter fill, optional subtle outline |
| Selected | Mint/selection border + explicit check or selected text; persisted user choice |
| Focused | 2–3 px warm high-contrast outer ring (2 px gap if feasible); does not change selection |
| Selected + focused | Both are visible independently |
| Pressed | Small fill change; no scale animation required |
| Disabled | Muted style, explicit adjacent explanation if action matters |
| Error | Clear label, icon, error accent plus corrective action |

Focus style must survive player-colored backgrounds and not rely on glow. Pointer hover is not focus unless the existing accessibility model specifically needs that. No focus outline on all controls by default.

## Motion and images

120–180ms transitions for menus/selection only if supported and cheap; otherwise static transitions are correct. Do not introduce a continuously ticking timer, particle animation, animated blur, or idle render loop to improve appearance. Ensure reduced-motion or no-animation behavior.

Use original geometry and icons from existing licensed app resources or simple framework primitives; do not scrape proprietary art. Actual pack icon support is a future M2 integration; M1.5 uses deterministic fixture icons. Test missing icon, transparency and unusual aspect ratio (contain, not crop). Keep pack icon small and recognizable.

## Rune implementation notes

These are design tokens and intended behaviors, not concrete Rune widget APIs. Inspect the pinned examples and current app for text measurement, stack/grid or flex layout, rounded corners, border/focus effects, pointer/key events and tooltips. Use real framework types and existing abstractions. When an effect is unsupported, prefer clear flat styling over custom GPU work or external web content. Document any deviation in progress report.
