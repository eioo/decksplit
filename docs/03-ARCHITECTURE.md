# Architecture and persistence

## Core principle

UI, domain state and hardware/runtime effects are independently testable. Prefer reuse of the working PartyDeck runtime over rewriting the compositor/input system. Preserve the existing Python backend until the new UI/session can drive it end to end; a Rust migration is optional and later, not a prerequisite.

```mermaid
flowchart TD
  UI[Rune lobby] --> A[Application actions / reducer]
  A --> S[Session coordinator]
  A --> D[Prism catalog and settings]
  A --> C[Controller catalog and bindings]
  S --> B[Legacy backend adapter / future Rust backend]
  B --> P[Persistent player Prism instance]
  S --> R[PartyDeck-derived runtime adapter]
  R --> G[Gamescope per slot]
  G --> W[Bubblewrap isolated game process]
  W --> B
  S --> L[Logs and process supervisor]
  D --> F[Local config / registration]
  C --> F
  T[Optional server tools] --> P
```

The diagram is conceptual. The runtime adapter actually invokes the isolated backend launch command; it does not depend on Rune or call the session coordinator recursively.

## Suggested repository structure (adapt as verified)

```text
crates/
  decksplit-core/      # model, IDs, pure layout, validation, matching, state machine
  decksplit-platform/  # Linux devices, filesystem, process, runtime dependency discovery
  decksplit-prism/     # Prism catalog/legacy bridge; optional native implementation later
  decksplit-runtime/   # extracted/reused PartyDeck runtime integration
  decksplit-ui/        # Rune UI, input focus, view state
  decksplit-cli/       # optional developer diagnostics / headless commands
```

Do not create all crates before M1 needs them. A small app plus a core library is enough at first; module boundaries matter more than package count. Keep device paths, command spawning and all OS-specific effects behind trait or function boundaries. No cyclic crate dependencies. Rune types must not appear in business/session identity or persistence types. Not all suggested components need to be implemented as separate traits immediately.

## Models / contracts

Use serde for settings/IPC once chosen. Example shapes are illustrative, not Rust code/APIs from the upstream repositories:

```text
BasePackId      = opaque Prism instance directory ID within a configured root
PlayerId        = stable random UUID or migration-friendly established internal ID
OfflineAlias    = validated Minecraft-compatible name
ControllerKey  = stable fingerprint (see 04), never /dev/input/eventN
LiveController = ephemeral connection ID + grouped device nodes + fingerprint evidence
Slot            = player ID + live controller ID + rectangle + launch mode
SessionPlan     = pack ID + slots + layout + optional server + account policy
SessionId       = new local run identifier
```

One player and one controller maximum per session slot and vice versa. Slot index is presentation/runtime ordering only, not saved identity. Pack display name, player display name, alias, and internal IDs are all separate concepts. If changing a Minecraft offline alias changes the identity of a world player, explain that before allowing it; do not silently rename existing saved aliases or remap established instance IDs.

Proposed *new* GUI preferences file: `<root>/decksplit-native.json`, with schema version and atomically written JSON. This is separate from the authoritative existing v4 pack/player state during transition. Avoid two independent writers to the legacy file.

```json
{
  "schema_version": 1,
  "last_base_id": "opaque-prism-base-id",
  "players": [
    {"id": "stable-player-id-1", "display_name": "Kalle", "offline_alias": "Kalle"}
  ],
  "controller_bindings": [
    {"fingerprint_kind": "serial", "fingerprint": "local-opaque-hash", "player_id": "stable-player-id-1", "label": "Kalle's controller"}
  ],
  "pack_preferences": {
    "opaque-prism-base-id": {
      "layout": "horizontal",
      "server": null
    }
  }
}
```

Validate schema type/version, uniqueness, paths, alias, and unknown/optional fields on read. Store on the Deck with appropriate private permissions. Unknown future schema => explicit migration requirement, no rewrite. Write to same-directory temp, fsync where appropriate, atomic rename, locking if multi-process. Preserve backup before schema migration. No credentials in this settings file. Do not mix display labels with path components.

## Legacy bridge: the safest first runtime milestone

The current `ref/decksplit-v043/decksplit4.py` CLI and tests are the reference, not a compiled Rust crate. Read actual code and run tests before changes. Current v4 launch expects PartyDeck's mounted game-N and profile HOME layout; don't spoof those variables, guess player names from /tmp, or manually spawn Java.

Create a new, narrow, non-GUI bridge in a working copy / new maintained directory, never edit references in place. Start by adding testable explicit-player launch mode to the legacy backend:

- `list-packs --json`: actual base catalog with canonical ID/display/version, recommended controller mod status.
- `prepare --base-id ID --player-alias NAME [--server HOST]`: lock and prepare the persistent player instance, accounts, fullscreen, mod synchronization, overlays, runtime directory. In practice preparation and launching must maintain one per-player lock across the entire process lifetime. Avoid a two-command gap where no lock is held.
- `launch-player --base-id ID --player-alias NAME [--account ACCOUNT] [--server HOST]`: explicit trusted alias from Rust session plan, invoked **inside** that slot's isolated display/device environment; retain live process supervision. No dependency on PartyDeck profile HOME inference. Continue passing current env, use `PrismLauncher --dir ... --launch ... --profile ... --offline ...` based on the verified current launcher. Existing legacy command remains intact.
- `diagnose --json`: nonsecret status; consider versioned JSON results, stdout for machine-readable events and stderr for human logs. Preserve numeric exit status, don't parse human messages as control protocol.

The above command names are a proposed interface, not currently implemented. Make a separate bridge module and document the chosen protocol. The new GUI can call list/diagnose and run launch inside isolated child process without relying on inline shell interpolation. Use argument arrays, explicit working dirs and inherited isolation environment. Avoid global shell eval; do not print raw tokens or full account JSON.

Keep the old manager/launchers/handlers and a recovery option intact. The legacy backend must remain usable independently. If the user's actual installation differs from v043, inspect read-only and preserve the old state.

## Session lifecycle

State machine sketch:

```text
Idle -> Validating -> Preparing -> Starting -> Active -> Stopping -> Finished -> Idle
          |             |           |            |
          +----------- Failure <----+------------+
```

Each slot independently: Pending, Preparing, DisplayStarting, LauncherStarting, Running (launcher running, game readiness distinct), Exiting, Exited, Failed. User choices: cancel startup, stop all, retry failed slot when proven safe. Prevent repeat Play during an active plan. Snapshot immutable plan and controller bindings at Play; future hotplug cannot silently change it. Revalidate hardware paths and root before each spawn.

Coordinator owns process handles, launches children in explicit groups/session strategy compatible with PartyDeck's real runtime, records phase and log, waits/reaps. Maintain one game process/launcher per player; cleanup in reverse order. Stop gracefully first; only after timeout and explicit documented policy signal owned process group, never kill system-wide Java, Steam, unrelated Prism or all processes by name. No root privileges. Signal cancellation propagates to child display/sandbox, then release locks. Preserve logs on failure. Detect unexpected display death and child exit; no stale PID-only kill after PID reuse.

Do not change device isolation or build a new wrapper until the existing working branch is characterized. In an initial bridge driven by unmodified PartyDeck, capability for direct launch might not exist: a temporary adapter may generate/launch supported handler data but should not automate GUI clicks or edit active runtime data. An explicit reusable runtime API is the target.

## Work scheduling / UI

All expensive disk hashing, controller enumeration, subprocess waits, network, JSON updates and log writes are background effects. Use a channel/event boundary into Rune state (verify pinned API). Use cancellation token/request identity so stale scan results cannot replace a newer catalog. UI state reducer has pure deterministic actions and fixtures. Avoid idle polling the filesystem every frame. Debounce device changes; keep controller input stream separate from application configuration writes.

## Migration and reversibility

- Reference snapshot provides existing schema, stable instance ID function, sync semantics, process checks and tests. Do not change old identities just to adopt UUID-based players.
- Native GUI preferences maintain a mapping from stable PlayerId to old alias and canonical instance IDs. Treat legacy `decksplit-v4.json` as authoritative for created players until a tested migration. Do not assume a v4 registration exists for every base pack; validate/create pack state without PartyDeck handler registration once new runtime is ready.
- Copy/migrate old preferences only after explicit user consent, when all games and Prism/PartyDeck are closed. Dry-run summary with base ID/alias mapping and collisions. Do not automatically delete, rename, copy worlds from old PartyDeck overlay folders, or assume they are empty.
- Atomic transactions and versioned backups for state updates. Detect a generated instance collision, missing mapping or unsafe link; fail with repair guidance rather than adopting it silently.
- No need to migrate all Python code to Rust before a useful MVP. When porting, keep behavioral fixture tests and compare output/command arrays for equivalence; run old and new implementations against copied fixtures, not the live installation.
