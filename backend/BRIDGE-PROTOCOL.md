# DeckSplit bridge protocol (M5, schema 1)

`backend/bridge.py` is the maintained M5 adapter over the maintained v0.4.3 backend
(`decksplit.py`/`decksplit4.py`). It is independent of Rune and is invoked inside each isolated
runtime slot by the session coordinator. Old legacy launch/manager entry points remain intact.

## Commands

All commands take an optional global `--root PATH` (default `~/partydeck-minecraft`) before the
sub-command. Paths are resolved without following managed symlinks where the legacy backend
already refuses links.

- `list-packs --json` — read-only base pack catalog. Returns one JSON document:
  `{"schema_version":1,"bridge_version":"0.4.3-bridge.2","packs":[{"base_id","display_name",
  "version","controlify","registered"}]}`. Generated `decksplit-*` and registered legacy player
  instances are excluded using v4 rules. No files are created or changed.
- `diagnose --json` — nonsecret status document (root, Prism directory/executable presence, v4
  state presence/schema, pack/registered-player counts, accounts presence, Controlify override
  presence). Never includes account records/tokens, raw env or runtime secrets.
- `prepare --base-id ID --player-alias NAME [--server HOST[:PORT]] [--account PROFILE]` —
  explicit-player preparation only: validates inputs, takes the per-player lock, registers the pack
  in `decksplit-v4.json` **without** writing a PartyDeck handler/.pd2, creates/reuses the persistent
  player instance using legacy IDs, synchronizes mods, applies Controlify overrides (or logs a
  nonblocking warning), selects an existing eligible Prism account, configures fullscreen/optional
  slot geometry, and prepares the private `v4-runtime` directory. Emits a single `prepared` event.
  Does not spawn Minecraft/Prism. The lock is released when `prepare` exits; the launch path never
  relies on a prepare/launch gap.
- `ensure-fullscreen` — applies the default fullscreen options (`fullscreen:true` and, for
  modern Minecraft, `exclusiveFullscreen:true` unless `DECKSPLIT_FULLSCREEN_MODE=borderless`) to
  every safe instance directory under `PrismLauncher/instances`; emits a single `fullscreen` event
  with the sorted updated instance IDs. Skips symlinks, hidden directories and unsafe instances.
  Existing options are preserved; missing/stub options are seeded from
  `minecraft/config/modpack_defaults/options.txt` or a valid data `version:` is discovered from a
  sibling instance/client jar. `startedCleanly:true` is set so Minecraft's interrupted-startup
  fullscreen reset does not undo the setting, and matching modpack defaults are updated too.
- `export-mrpack --base-id ID [--output PATH]` — exports an unmodified base instance as a
  `.mrpack` archive without changing the instance. Prefers Prism's cached original Modrinth
  archive when its embedded index matches the instance (`source:"prism-cache"`), otherwise rebuilds
  from the instance's `mrpack/modrinth.index.json` and filtered game overrides
  (`source:"rebuilt"`), otherwise synthesizes a minimal index from `mmc-pack.json` and
  `mods/.index/*.pw.toml` (`source:"generated"`). Default output is
  `<root>/exports/<name>-<version>.mrpack`; writes atomically and rejects symlink/unsafe paths.
  Emits `{"schema_version":1,"event":"exported","base_id":"...","path":"...","source":"..."}`.
- `launch-player --base-id ID --player-alias NAME [--server HOST[:PORT]] [--account PROFILE]` —
  the production launch path. Validates inputs, acquires the per-player `flock`, performs the same
  preparation **while holding that lock**, emits events, starts the portable Prism executable with
  the legacy `--dir/--launch/--profile/--offline/--server` arguments, and holds the lock until both
  Prism and any live Java process belonging to that player instance have exited. The child's
  stdout/stderr go to the bridge's stderr; structured events stay on stdout. Returns the child's
  numeric exit status (or `128 + signal` if killed by a signal).

`--player-alias` must be a non-Guest, 3–16 ASCII alphanumeric/underscore Minecraft offline alias.
`--server` is optional; when omitted, the pack's saved v4 server setting is used. `--account` is an
existing Prism profile name and must match an eligible account; no account is created and no
credential is emitted. Errors exit `1` (argparse usage errors exit `2`).

## Structured events (`launch-player` stdout)

Line-delimited JSON objects, one per line, flushed immediately:

```json
{"schema_version":1,"event":"prepared","bridge_version":"0.4.3-bridge.2","base_id":"...","player_alias":"Kalle","instance_id":"decksplit-...","controlify_detected":true,"fullscreen":"fullscreen:true, exclusiveFullscreen:true","warnings":[]}
{"schema_version":1,"event":"starting","base_id":"...","player_alias":"Kalle","instance_id":"decksplit-..."}
{"schema_version":1,"event":"child_started","pid":12345}
{"schema_version":1,"event":"exited","exit_code":0,"signal":null}
```

On failure, a structured error event (for `prepare`/`launch-player` and `--json` modes) is emitted on
stdout and a human message on stderr:

```json
{"schema_version":1,"event":"error","code":"invalid-alias","message":"..."}
```

Error codes include `invalid-alias`, `invalid-server`, `invalid-account`, `invalid-base`,
`export-failed`, `root-missing`, `state-missing`, `state-invalid`, `player-running`,
`account-not-found`, `launch-failed` and `runtime-error` (legacy validation/OS errors). Failed launch attempts append
only the sanitized human message to `v4-logs/launch-errors.log`.

## Security / privacy boundaries

No account JSON, access tokens, session IDs, raw device paths, full unredacted launcher argv or
environment values are emitted in events/logs. The bridge inherits the slot's isolated environment
(display/input/device masking) and does not grab devices, change permissions, install system
configuration, or modify `ref/`; it uses explicit argument arrays and no shell interpolation.
