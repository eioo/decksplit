# Reference findings — 2026-12-20

Local pinned checkouts under `ref/` were inspected read-only. They are not runtime dependencies of
DeckSplit and were not modified.

## Pins

- **Rune commit:** `711cf8162f4dd167c7c3a6d05b51ddc24c245e5d` (`ref/rune`, worktree clean). Used in
  `Cargo.toml` as a single pinned git dependency:
  `rune = { git = "https://github.com/anomalyco/rune", rev = "711cf8162f4dd167c7c3a6d05b51ddc24c245e5d" }`.
- **PartyDeck installed build / source commit:** tag `v0.8.7-f`, commit
  `f5168d47f6254d04127fbbcc4d5fd385e44bf24b` (`ref/partydeck`, worktree clean). Submodule
  `deps/gamescope` is at `55626e9554b1aa88aa90ff9d9a761a2aeb931ab6` (prefixed `-` in
  `git submodule status`, i.e. not initialized in the reference checkout).
- **Legacy version:** DeckSplit v0.4.3 snapshot in `ref/decksplit-v043/` (not a git checkout).
- **Rust/cargo/OS:** `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, `cargo 1.99.1 (5f94df478 2026-08-27)`;
  host Linux `7.3.9-2-cachyos` x86_64 GNU/Linux. Workspace toolchain pinned by
  `rust-toolchain.toml` to `1.99.1` with `clippy` and `rustfmt`. Headless rendering used Vulkan
  RADV (`AMD Radeon RX 6750 XT`, `RADV NAVI22`).
- **License paths:** `ref/rune/LICENSE` — MIT, `Copyright (c) 2026 Anomaly`;
  `ref/rune/THIRD_PARTY_NOTICES.md` — bundled third-party assets/notices;
  `ref/partydeck/LICENSE` — MIT, `Copyright (c) 2026 wunner`;
  `ref/partydeck/COPYING.md` — separate GPL-3.0 notice for bundled UMU Launcher.
  `THIRD_PARTY_NOTICES.md` records the Rune/PartyDeck MIT notices. M0/M1 copied no reference code;
  later runtime extraction must record source path, commit, license and modifications.

## Rune verified

| Capability | Actual file/symbol/example | Command/result | Open question |
|---|---|---|---|
| Native hello | `ref/rune/examples/hello/src/main.rs` (`AppSpec`, `view`, `rune::run`); `ref/rune/crates/rune/README.md` pinning/example guidance | `cd ref/rune && cargo run -p hello -- --snap /tmp/opencode/hello.png --scene on` **failed before build** while updating crates.io/git: `failed to get psychoscript as a dependency of package rune-psychoscript`, missing pinned rev `8e22e3f360341c831c7483b6fa3589da310fd180`, URL rewritten to `git@github.com:anomalyco/psychoscript`, `no authentication methods succeeded`. Host global git config has `url.git@github.com:.insteadof https://github.com/`. It was not altered and `ref/rune` was not patched. The downstream workspace piece pins the same Rune `rev` and built/ran without `psychoscript` (`target/debug/decksplit-app`). | Run the upstream workspace hello on a host without the SSH rewrite or with access to that optional workspace crate; this is an environment/checkout blocker, not a DeckSplit Rune dependency failure. |
| Headless PNG/tree/input | `ref/rune/crates/rune/README.md` "Agent tooling" and "Headless input scripts"; `crates/rune` headless CLI flags; app `AppSpec::new` scenes | Debug build supports `--scene`, `--list-scenes`, `--size WxH`, `--scale`, `--snap PNG`, `--tree JSON`, `--script FILE.json`, `--at mark:end`. Produced 42 exact-pixel PNG/tree pairs (`--scale 1`) and 25/25 passed scripted checks. Release builds need Rune's `tooling` feature for these flags; current release build opens the GUI instead (verified `--list-scenes` opened a window and was terminated). | Decide whether release packaging should enable `tooling` for diagnostics or keep headless tooling debug-only. |
| Focus/navigation | `ref/rune/crates/rune-el/src/el/focus.rs` (`on_focus_change`, `on_focus_change_any`), `crates/rune-el/src/el/scroll.rs` (`scroll_into_view`, `scroll_margin`); Rune README accessibility defaults (`key`, `role`, `label`, focusable) | App-level focusable helpers set `key`/`role`/`label`/`focusable(true)`/`focus_on_press`/`press_on_return`; focus changes call `tx.scroll_into_view`, compact lobby uses `.scroll_margin(8.0)`. Scripted Tab/Shift+Tab/Enter and compact 800×600 focus scrolling pass. | Physical controller/steam-deck navigation (stick repeat/deadzone/modal priority) is app-level and deferred to M3; no global key injection in M1. |
| Worker state updates | `ref/rune/crates/rune/README.md` `Latest<T>`, `task::spawn`/`task::serve`, `Tracked`/`Selector`, `on_ready` launch guidance | M1 is synchronous deterministic fixture state; no filesystem/worker I/O or idle timers are used. | Use background work/generation tokens for Prism discovery in M2 and controller hotplug in M3. |
| Accessibility / headless tree | Rune README "Accessibility"; `--tree` output; app `role("dialog")`, `role("alert")`, `role("status")`, labels, stable keys | Generated 42 trees at 3 sizes; script assertions inspect dialog roles, alert/status helper roles, labels, focused key and rects. | AT-SPI2 screen-reader behavior on actual SteamOS hardware remains unverified. |

## PartyDeck runtime extraction map

| Capability | Upstream path/symbol | Dependencies | Proposed reuse | Verified? |
|---|---|---|---|---|
| Input enumeration/grouping | `src/input.rs`: `DeviceType`, `DeviceInfo`, `InputDevice`, `scan_input_devices`, `hidraw_siblings`, `js_siblings` (js grouping lives in `launch.rs`); `Cargo.toml`: `evdev = "=0.13.0"` | `evdev`, `/sys/class/input`, app-level `PadFilterType` (`app.rs`), `PATH_*` via launch | Extract a small platform enumerator/grouping adapter in M3, preserving evdev classification, vendor `0x28de` Steam Input filter, sorted stable ordering, hidraw/js sibling discovery; replace path-only identity with persistent evidence + session-only rules. | Source read only; not built or hardware-tested here. |
| Device isolation | `src/launch.rs`: `launch_cmds`, `host_bwrap`, `--dev-bind / /`, `--tmpfs /tmp`, `--tmpfs /dev/input`, `--bind /dev/null` for masked hidraw, `/dev/input` device binds, `profile_unique_dirs` bind of profile HOME/`windata`, gamescope-kbm `--backend-disable-*`/`--libinput-hold-dev`/`--grab` | `bwrap`/`bubblewrap`, gamescope, profile dirs, `Handler`, `PartyConfig`, `Instance`, `DeviceInfo` | Reuse exact masking/grouping contract behind a runtime plan/adapter in M4; preserve host bwrap selection for AppImage; do not claim complete security sandbox. | Source read only; input isolation not hardware-tested. |
| Gamescope | `src/launch.rs`: `launch_game`, `launch_cmds` (`gamescope -W <w> -H <h>`, env `SDL_VIDEODRIVER=x11`, `SDL_JOYSTICK_HIDAPI=0`, `ENABLE_GAMESCOPE_WSI=0`, KBM flags, `--` before bwrap); `BIN_GSC_KBM`/`gamescope`; `deps/gamescope` submodule | gamescope or vendored fork, runtime/proton handler fields, Steam runtime paths | Keep verified upstream `v0.8.7-f`/Gamescope behavior and compare exact command arrays before replacing anything; extract only required subset in M4. | Source read only; submodule not initialized; no runtime run. |
| Geometry/KWin | `src/monitor.rs`: `Monitor`, `get_monitors_x11`, `get_x11_dpi_scale`, `get_monitors_errorless` (X11 RandR, filters phantom simpledrm outputs, env override); `src/instance.rs`: `set_instance_resolutions`, `set_instance_resolutions_multimonitor` (2-player split by `vertical_two_player`, 3+ 2×2, lowres raise); `src/util.rs`: `kwin_dbus_start_script`, `kwin_dbus_unload_script`; `res/splitscreen_kwin*.js` | `x11rb`, `zbus`, KWin session DBus, `PartyConfig`, `Monitor` | Pure Rust `decksplit-core::geometry` implements M1 contract (integer exact coverage, odd pixel distribution, 2-player horizontal/vertical, 3-auto pending validation, 4 grid); later M4 runtime adapter integrates Gamescope/KWin displays from real monitor data. | Geometry unit-tested in workspace; PartyDeck monitor/KWin integration not run here. |
| Gaming mode | `res/GamingModeLauncher.sh` (`./partydeck --kwin --fullscreen > log.txt`); `src/main.rs` `--kwin` (spawns `kwin_wayland`, filters `--kwin`); `src/app/app.rs` comment/options for `XDG_CURRENT_DESKTOP=gamescope`, `enable_kwin_script` | SteamOS gaming session, kwin_wayland, Steam shortcut setup | Preserve proven launcher strategy/shortcut flow in M4/M9; verify on Deck before promising Gaming Mode behavior. | Source read only; hardware pending. |
| Process cleanup | `src/launch.rs` `launch_game` spawns all commands, sleeps between starts, waits handles sequentially with `?`; `src/app/app.rs` unloads KWin script after launch; `src/util.rs` `clear_tmp`, `fuse_overlayfs_unmount_gamedirs` | std processes, overlayfs, profile tmp dirs | Do not copy this naive wait as supervision; implement owned child process groups/timeouts/graceful stop, preserve log boundaries, kill only owned slots and unmount owned tmp. | Source read only; cleanup behavior not validated here. |
| Profiles/HOME | `src/profiles.rs`: `create_profile`, `create_profile_gamesave`, `scan_profiles`, `remove_guest_profiles`, `GUEST_NAMES`; `src/launch.rs` `profile_unique_dirs` binds profile home/windata; `src/paths.rs` global `PATH_PARTY`/`PATH_STEAM` constants | global paths, filesystem, Goldberg/proton options | Minimal profile isolation only where runtime needs it; legacy v4 keeps canonical Prism data with private launcher runtime dirs and `launch.sh`; remove UI-coupled globals in maintained adapter. | Source read only; globals/coupling documented, no extraction yet. |
| Handler mounts | `src/handler.rs`: `Handler`, `from_json`, `get_game_rootpath`/`get_imgs`, `game_null_paths`; `src/launch.rs` null-bind handling; `src/app/app.rs` `PartyConfig`, `ConfigOverrides`, `profile_unique_dirs`, `vertical_two_player` | eframe app state, JSON handlers, resource paths | Do not expose general game launcher UI; retain only narrow legacy/fallback handler path if needed by M5. DeckSplit M1 has no handler/runtime code. | Source read only. |

## Legacy bridge

- **Current canonical IDs and state:** `ref/decksplit-v043/decksplit4.py` defines
  `key(*parts)` as `sha256("\0".join(parts))[:20]`, `player_id(base, name) = "decksplit-" + key(base, name)`,
  pack key `key(str(root), base_id)`, and persistent state in `<root>/decksplit-v4.json` (schema 4).
  Generated player instances are normal Prism instances named `display - player`; base candidates
  exclude generated `decksplit-*` IDs and registered player IDs (`bases`). `decksplit.py` supplies
  `instance_dir`, `game_dir`, `clone`, `manifest` (SHA-256 per relative file), `pack_signature`,
  `same_core_with_runtime_changes`, `atomic` (temp+fsync+rename, mode), `require_closed`,
  `choose_launch_account` (existing Prism account only), `set_instance_account`, `partydeck_profile`
  (derives alias from PartyDeck `HOME`), and `steam_shortcut`.
- **Launch command/protocol:** handler `v4-handlers/<pack-key>/launch.sh` executes
  `python3 <root>/v4/decksplit4.py --root <root> launch --base <base-id> --game-root "$PWD" "$@"`.
  `launch` validates `game-[0-3]`, derives alias from `HOME`, takes per-player `flock` + config lock,
  calls `desktop_prism_closed`, `ensure_player`, `synchronize`, optional `apply_controlify_overrides`,
  account selection, `configure_fullscreen`, optional `match_slot_size`, builds private `v4-runtime`
  (symlinked shared caches + private metadata/accounts), then runs
  `PrismLauncher --dir <runtime> --launch <instance-id> --profile <account> --offline <alias> [--server <addr>]`
  via `subprocess.call` inside the PartyDeck-isolated environment.
- **Needed narrow changes (later milestone):** add a maintained bridge command accepting explicit
  validated `--player-alias` instead of inferring from PartyDeck `HOME` (keep old command intact);
  keep one per-player lock until actual Java exit and supervise processes without relying on Prism
  exiting last; provide versioned structured events/status; preserve existing v4 IDs/state, backup
  retention, mod sync, account privacy and no-secret logs. M0/M1 did not change the legacy code.
- **Legacy tests:** reran from `ref/decksplit-v043`: `python3 -m unittest -v` → **27 tests OK**
  (`test_v4`: 18, `test_serverpack`: 9). These are fixture/mock tests (README says they simulate
  Prism/PartyDeck; server generator path uses fixture/mocked execution); they do not prove a real
  Steam Deck session. `ref/` remains unmodified.

## Unknowns / blockers

- Upstream Rune workspace `hello` could not run due the `psychoscript` git dependency/global SSH URL
  rewrite described above. The pinned Rune dependency builds and renders headlessly in our app.
- No physical Steam Deck hardware access in this environment: SteamOS build, Gaming Mode shortcut,
  real controller enumeration/hotplug, Gamescope/KWin isolation, Prism bridge, accounts, fullscreen
  and real game launches remain unverified.
- PartyDeck `deps/gamescope` submodule is not initialized in the reference checkout; later runtime
  extraction must verify the exact fork build and licenses.
- Release binary headless tooling flag remains a packaging choice (see Rune table).
- Legacy tests are fixture/mock only; no real v4 launch or Prism data was touched.

## First implementation slice

Completed in M1 as the native Rune fixture lobby: pure `decksplit-core` state/validation/geometry
with tests; original Rune 1280×800/1280×720/800×600 UI with pack picker, player/controller rows,
assignment modal with conflict/session-only handling, layout/server cards, preflight warnings vs
blockers, nonblocking Controlify warning, and clearly labeled fixture Play simulation. No real
Prism/controller/process effects; M2+ remains unstarted pending review.
