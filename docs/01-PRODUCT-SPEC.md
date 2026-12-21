# Product specification

## Goal

DeckSplit is a controller-first Minecraft Java split-screen launcher. Make a couch multiplayer session feel like launching a console game. Players should choose a pack, connect controllers, and press Play; no manual PartyDeck handlers, duplicate Prism instances, account prompts, typing IPs every session, or per-run controller assignment.

Prism Launcher remains the primary interface for installing/modifying modpacks and managing legitimate Minecraft accounts. DeckSplit handles the orchestration; Controlify or another compatible mod handles in-game controller behavior. Do not reimplement Minecraft, an account system, a mod repository, or general-purpose launchers.

## Supported scope

- First-class Steam Deck / x86_64 SteamOS, both KDE Desktop Mode and Steam Gaming Mode. Other Linux distributions are best-effort after the Deck is stable.
- Native portable Prism installation under `<executable directory>/data/PrismLauncher` by default (managed root next to the app executable), configurable via `--root`/`DECKSPLIT_ROOT`; an existing legacy `<executable directory>/partydeck-minecraft` root is renamed to `data` on startup when `data` is absent so existing Prism/player/preferences data is preserved, and existing installations remain usable via an explicit root (the legacy v0.4.3 backend keeps `~/partydeck-minecraft` when run directly). Do not require a separate Flatpak, sudo or SteamOS system modifications.
- 1–4 local players; separate JVMs, isolated game files, input devices and nested display. Use proven PartyDeck-derived runtime; no true single-JVM rendering or Java invasive hooks.
- Multiple arbitrary base modpacks (no P1), named per-player instances visible/editable in Prism.
- Gamepad navigation plus mouse/keyboard support; explicit controller assignment and persistent mappings.
- Horizontal top/bottom, vertical left/right and automatic layout. 3/4-player geometry must be tested. No wasted aspect-ratio bars when supported fullscreen works.
- Optional per-pack default server host/port, manual LAN join remains available. Dedicated server ideally runs on another machine.
- Default mod inheritance with personal additions/exclusions; Independent mode; no automatic Minecraft/loader/world upgrades.
- Controlify recommended, not required. Override JSON merges only specified settings into existing compatible profile files.
- Optional server generation and private deployment scripts stay separate. No credentials in the GUI or repository.

## Happy path

### First-time configuration

1. Launch the native DeckSplit application. Detect portable Prism and existing v4 installation. If absent show a guided setup screen; first MVP can reuse the previous installer rather than implementing new downloads immediately.
2. Open Prism using a prominent action. User signs in with an eligible account, installs any compatible desired modpack, optionally adds Controlify, launches to title screen once to warm Java/libraries/assets. Close games and Prism.
3. DeckSplit refreshes the instance list automatically or on explicit Refresh. Show base pack name, icon when available and Minecraft/loader versions. Do not show generated player copies in the selector.
4. Connect controllers; device cards appear in real time. Assign each controller to a new or existing player. Use a button press to identify a specific controller, not a guess based on list order. Save assignments.
5. Select layout and optional server endpoint; press Play.
6. Preflight checks ready state. Informational warnings (missing Controlify, not-yet-tested offline) never require opting through an unnecessary modal every launch; hard blockers (duplicate assignment, unsafe paths, missing account, running instance, invalid server address, missing runtime dependency) are actionable.
7. DeckSplit creates or reuses one persistent Prism instance per occupied slot. Sync mods, merge profile overrides, set fullscreen, configure selected eligible account/offline alias, then launch using isolated runtime.
8. If configured, each player joins the same server through existing Prism supported launch options; otherwise title screen/manual LAN join. No password/file secrets logged.
9. On exit, show session summary and return to launcher. All child resources are released; no orphan gamescope, Java, overlay directories or locked device state.

### Repeat use

Open DeckSplit: previous base pack, server, layout and controller-to-player mapping are restored. Controllers that were recognized and previously assigned populate slots automatically. Missing controllers are displayed as disconnected without allocating a JVM; select replacements or leave them out. Reordering connections never changes a player's identity. Changing a controller never changes a player's Minecraft saves.

Example canonical instances:

```text
Fabulously Optimized
Fabulously Optimized - Kalle
Fabulously Optimized - Alina
Tekkit
Tekkit - Kalle
Tekkit - Matti
```

Generated copies are lazily created, keyed by stable base instance ID + stable player identity, not display name or slot. Legacy instances use the established IDs; preserve existing player data. See 05 for migration rules.

## Product decisions

- Main app is called DeckSplit; original visual identity, not a replica of PartyDeck, Prism, Steam or Minecraft UI.
- Single-screen lobby is primary. Secondary compact dialogs: player assignment, layout, server, pack details, preferences, diagnostics.
- Save defaults per pack where useful; controller→player mapping global to the installation unless explicitly changed. Physical controller mapping never determines online account ownership.
- Display labels may be Unicode; Minecraft offline aliases must meet the real launcher name constraints (3–16 ASCII letters/digits/underscore in legacy backend). Unique names/aliases enforced. Do not manufacture auth records.
- No silent automatic login changes or server security changes. Offline aliases only where supported by the existing legitimate eligible account and intended LAN/offline-compatible server. Online-authenticated play may need separate legitimate accounts; do not promise online servers accept aliases.
- GUI launch should avoid repeated manual configuration; guide user to correct Prism settings when appropriate.
- Always allow launching a session without Controlify after warning; alternate controller solutions remain valid.
- No mandatory server generation, account duplication, telemetry, Steam emulator or Proton support.
- Performance is a feature: launcher must use negligible idle CPU and release heavy resources during gameplay where feasible. Do not add a background compositor to render Minecraft frames yourself; existing Gamescope does the work.

## Acceptance criteria for useful MVP

- On the actual Deck, choose a real Prism base pack, identify two controllers, assign Kalle and Alina, launch 2 real games and play simultaneously without cross-input.
- Quit normally and relaunch with no controller reassignment when the same identifiable devices reconnect.
- Both instances use distinct persistent saves/settings and correct aliases, and appear under the expected names in Prism.
- Both panels fill available area using the supported fullscreen setup.
- Missing Controlify shows nonblocking warning; default guides scale 2 applies when compatible profiles exist.
- After editing the base's mods in Prism, inherited player instances update, custom mods/exclusions remain, no world is overwritten.
- User can select a second pack without modifying the first.
- Original v4 installation remains usable throughout migration.
