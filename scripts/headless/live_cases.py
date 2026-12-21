"""Live catalog/controller headless cases and verifiers for temp fixture roots."""

from __future__ import annotations

import json
import shutil
import subprocess
import tempfile
import time
import zipfile
from pathlib import Path

from support import (
    CONTROLLER_FIXTURES,
    DECK_SERIAL_FINGERPRINT,
    FIXTURE_ROOT,
    PORT_FINGERPRINT,
    ROOT,
    SCRIPTS,
    Tree,
    XBOX_SERIAL_FINGERPRINT,
    check,
    element,
    replace_fixture_file,
    write_live_prefs,
)


def verify_live(
    case: str,
    tree: Tree,
    root: Path,
    legacy_before: bytes | None,
    exe_before: bytes | None,
    invalid_before: bytes | None,
) -> None:
    if legacy_before is not None:
        check(
            (root / "decksplit-v4.json").read_bytes() == legacy_before,
            "legacy decksplit-v4.json bytes must stay untouched",
        )
    if exe_before is not None:
        check(
            (root / "PrismLauncher/PrismLauncher").read_bytes() == exe_before,
            "harmless Prism executable must not be modified",
        )
    prefs_path = root / "decksplit-native.json"

    if case == "live_ready":
        check(not tree.has_key("catalog-status") and not tree.has_key("catalog-summary") and not tree.has_key("catalog-root") and not tree.has_key("catalog-prefs"), "lobby catalog status section should be removed")
        check(not tree.has_key("pack.refresh"), "lobby should not need a Refresh button")
        check(element(tree, "pack-title").get("text") == "Fabulously Optimized", "first sorted base pack should be selected")
        check(element(tree, "pack-subtitle").get("text") == "Minecraft 26.1 · Fabric 0.17.3", "live metadata should come from mmc-pack.json")
        check(not tree.has_key("catalog-indicator") and not tree.has_key("fixture-indicator"), "live header should not show a status chip")
        play_label = element(tree, "play").get("label", "")
        check("Play Minecraft" in play_label and "isolated split-screen slots" in play_label, "live Play should describe isolated Minecraft launch")
        check(tree.has_text("Ready to play"), "live footer should be ready to play")
        check(not tree.has_key("session-running"), "idle live lobby must not show a session")
        check(prefs_path.exists(), "native preferences should be created in the managed root")
        check((prefs_path.stat().st_mode & 0o777) == 0o600, "native preferences file should be mode 0600")
        prefs = json.loads(prefs_path.read_text())
        check(prefs.get("schema_version") == 1, "native prefs schema should be 1")
        check(prefs.get("last_base_id") == "fabulously-optimized-copy", "first selected live pack should be persisted")
        check(not (root / "decksplit-native.json").is_symlink(), "prefs should be a regular file")
        check(tree.label_contains("player.card:player-kalle", "Steam Deck Controller"), "Kalle should remember the Deck controller")
        check(tree.label_contains("player.card:player-kalle", "Connected"), "Kalle should be connected in live mode")
        check(tree.label_contains("player.card:player-alina", "Xbox Wireless Controller"), "Alina should remember the Xbox controller")
        check(tree.label_contains("player.card:player-alina", "Connected"), "Alina should be connected in live mode")
        hint = element(tree, "footer-controls-hint").get("text", "")
        for control_hint in ("D-pad / left stick move", "A select", "B back", "X refresh"):
            check(control_hint in hint, f"footer should expose controller hint {control_hint!r}")
        saved = prefs.get("controller_bindings", [])
        saved_keys = {(item.get("fingerprint_kind"), item.get("fingerprint")) for item in saved}
        check(("serial", DECK_SERIAL_FINGERPRINT) in saved_keys, "Deck fingerprint should survive preference persistence")
        check(("serial", XBOX_SERIAL_FINGERPRINT) in saved_keys, "Xbox fingerprint should survive preference persistence")
        raw_prefs = prefs_path.read_text()
        check("deck-builtin-serial" not in raw_prefs and "xbox-a1-serial" not in raw_prefs, "raw serials must never be persisted or logged")
    elif case == "live_picker":
        check(tree.dialog_keys() == ["pack-dialog"], "live pack picker should be open")
        for pack_id in (
            "fabulously-optimized-main",
            "fabulously-optimized-copy",
            "tekkit-main",
            "renamed-base",
        ):
            check(tree.has_key(f"dialog.pack_picker.pick:{pack_id}"), f"base pack {pack_id} should be listed")
        check(not tree.has_key("dialog.pack_picker.pick:decksplit-generated-1"), "generated player clone must be hidden in live picker")
        check(not tree.has_key("dialog.pack_picker.pick:legacy-player-pack"), "legacy-registered clone must be hidden in live picker")
        check(not tree.has_key("dialog.pack_picker.pick:invalid-json"), "invalid instance must not be listed")
        check(tree.has_text("Stable ID: fabulously-optimized-main"), "live duplicate main stable ID should be visible")
        check(tree.has_text("Stable ID: fabulously-optimized-copy"), "live duplicate copy stable ID should be visible")
        check(tree.has_text("Controlify: unknown"), "live packs should label unknown Controlify status")
        check(tree.has_key("dialog.pack_picker.pick:not-started-base"), "unstarted base pack should still be listed")
        check(tree.has_text("Not started — launch once in Prism Launcher"), "unstarted base pack should explain its readiness state")
        check(tree.has_key("dialog.pack_picker.export"), "pack picker should offer .mrpack export")
        check(str(root) in element(tree, "dialog.pack_picker.catalog_root").get("text", ""), "picker should show live root")
        check(not tree.has_key("dialog.pack_picker.refresh"), "live picker should not need a Refresh button")
    elif case == "live_unstarted":
        check(element(tree, "pack-title").get("text") == "Not Started Base", "unstarted pack should be selected")
        message = "Not Started Base has never been started. Launch it once in Prism Launcher to finish setup, then try again."
        check(tree.has_text(message), "unstarted base error should appear near readiness status")
        check(not tree.has_text("Ready to play"), "unstarted base must not report ready to play")
        check(tree.label_contains("play", "unavailable") and element(tree, "play").get("disabled") is True, "unstarted base must disable Play")
        check(tree.has_key("footer-status"), "footer readiness status should remain visible")
    elif case == "live_export":
        check(tree.dialog_keys() == ["pack-dialog"], "export should keep pack picker open with status")
        check(tree.has_text("Exported Fabulously Optimized as .mrpack"), "export status should report success")
        check(tree.has_text_containing("rebuilt from Prism instance files"), "export status should name export source")
        exported = sorted((root / "exports").glob("*.mrpack"))
        check(len(exported) == 1, "export should create exactly one .mrpack under root/exports")
        with zipfile.ZipFile(exported[0]) as archive:
            names = archive.namelist()
            check("modrinth.index.json" in names, "exported archive should contain modrinth.index.json")
            check("overrides/config/demo.txt" in names, "exported archive should contain instance overrides")
            check("overrides/mods/base.jar" not in names, "indexed mod downloads should not be duplicated as overrides")
            index = json.loads(archive.read("modrinth.index.json"))
            check(index.get("name") == "Fabulously Optimized", "exported index should preserve pack name")
    elif case == "live_prefs_switch":
        check(element(tree, "pack-title").get("text") == "Fabulously Optimized", "main pack should be selected at end")
        check(element(tree, "pack-subtitle").get("text") == "Minecraft 26.4.1 · Fabric 0.18.0", "main pack metadata should be active")
        check(element(tree, "layout-resolved").get("text") == "Left / right", "per-pack layout should restore for main")
        check(element(tree, "connection-title").get("text") == "192.168.1.50:25565", "per-pack server should restore for main")
        check(not tree.has_key("catalog-prefs"), "lobby status section should be removed")
        check(tree.dialog_keys() == [], "switching should leave no modal open")
        prefs = json.loads(prefs_path.read_text())
        check(prefs.get("last_base_id") == "fabulously-optimized-main", "global last pack should persist")
        main = prefs.get("pack_preferences", {}).get("fabulously-optimized-main", {})
        check(main.get("layout") == "left_right", "main layout should persist")
        check(main.get("server") == "192.168.1.50:25565", "main server should persist")
        tekkit = prefs.get("pack_preferences", {}).get("tekkit-main", {})
        check(tekkit.get("layout") == "automatic" and tekkit.get("server") is None, "tekkit should keep independent defaults")
    elif case == "live_refresh":
        check(tree.dialog_keys() == ["pack-dialog"], "watcher script should end in the pack picker")
        check(tree.has_key("dialog.pack_picker.pick:new-base-pack"), "filesystem watcher should discover new base pack automatically")
        summary = element(tree, "dialog.pack_picker.catalog_summary").get("text", "")
        check("6 base packs" in summary, "automatic rescan should report six base packs")
    elif case == "live_open_prism":
        check(tree.dialog_keys() == ["logs-dialog"], "Open Prism success should be visible in event log")
        check(tree.has_text_containing("Opened portable Prism Launcher via PrismLauncher"), "Open Prism success should be logged")
        check(not tree.has_key("session-running"), "Open Prism must not launch Minecraft")
    elif case == "live_open_prism_failure":
        check(tree.dialog_keys() == ["open-prism-dialog"], "missing executable should open error dialog")
        error = element(tree, "open-prism-error")
        check(error.get("role") == "alert", "Open Prism failure should be an alert")
        check("Portable Prism Launcher executable was not found" in error.get("text", ""), "missing executable reason should be shown")
        check(not tree.has_key("session-running"), "failed Open Prism must not start anything")
    elif case == "live_invalid_prefs":
        check(prefs_path.read_bytes() == invalid_before, "invalid/unsupported native prefs file must never be overwritten")
        check(element(tree, "pack-title").get("text") == "Tekkit", "pack switching should still work with invalid prefs")
        check(not tree.has_key("catalog-prefs"), "lobby status section should be removed")
        play_label = element(tree, "play").get("label", "")
        check("Assign at least one connected controller to play." in play_label, "invalid prefs should leave controllers unbound, not block catalog use")
        check("Native preferences" not in play_label, "prefs error itself must not be reported as a Play blocker")
    elif case == "live_missing_root":
        check(not root.exists(), "missing root must not be created by scan or prefs save")
        check(tree.dialog_keys() == ["issues-dialog"], "missing root details should open")
        check(tree.has_text_containing(f"Prism root not found at {root}"), "missing root blocker should name the root")
        check(tree.label_contains("play", "unavailable") and element(tree, "play").get("disabled") is True, "Play should be disabled for missing root")
        check(str(root) in element(tree, "issues-catalog-root").get("text", ""), "issues should include missing root path")
        check(not tree.has_key("pack.install_prism"), "--no-prism-install should hide the Install Prism action")
    elif case == "live_settings_controllers":
        check(tree.dialog_keys() == ["settings-dialog"], "Settings should open from the menu")
        summary = element(tree, "settings-controllers-summary").get("text", "")
        check(summary == "2 connected · 2 remembered · 0 ignored virtual · 0 issue(s)", "Settings should summarize connected/remembered controllers")
        check("Replay fixture:" in element(tree, "settings-controllers-source").get("text", ""), "Settings should label replay controller source")
        check(tree.has_key("settings-controllers-item:event10") and tree.has_key("settings-controllers-item:event11"), "both physical replay controllers should be listed")
        check(tree.has_text_containing("Steam Deck Controller — Unique serial · assigned to Kalle"), "controller list should show remembered owner by friendly name")
        check(tree.has_text_containing("Xbox Wireless Controller — Unique serial · assigned to Alina"), "second controller should show its owner")
        check(tree.has_key("dialog.settings.reconnect") and not tree.has_key("dialog.settings.refresh"), "live Settings should expose Rescan without a Refresh catalog button")
    elif case == "live_hotplug_reorder":
        check(tree.dialog_keys() == ["logs-dialog"], "hotplug script should end in Logs")
        for phrase in (
            "Controller re-matched by opaque identity after node change: Steam Deck Controller",
            "Controller re-matched by opaque identity after node change: Xbox Wireless Controller",
            "Controller disconnected: Steam Deck Controller",
            "Controller disconnected: Xbox Wireless Controller",
            "Controller connected: Steam Deck Controller",
            "Controller connected: Xbox Wireless Controller",
        ):
            check(tree.has_text_containing(phrase), f"hotplug log should contain {phrase!r}")
        check(tree.label_contains("player.card:player-kalle", "Steam Deck Controller"), "Kalle should keep the remembered controller after reconnect")
        check(tree.label_contains("player.card:player-kalle", "Connected"), "Kalle should reconnect on the new event node")
        check(tree.label_contains("player.card:player-alina", "Xbox Wireless Controller"), "Alina should keep the remembered controller after reconnect")
        check(tree.label_contains("player.card:player-alina", "Connected"), "Alina should reconnect on the new event node")
        check(element(tree, "players-count").get("text") == "2 players", "reordered controllers should fill two active slots")
        prefs = json.loads(prefs_path.read_text())
        saved = prefs.get("controller_bindings", [])
        check(len(saved) == 2, "hotplug/reorder must not rewrite remembered bindings")
        check({item.get("player_id") for item in saved} == {"player-kalle", "player-alina"}, "bindings should stay with their players")
    elif case == "live_conflict_preseed":
        check(tree.dialog_keys() == ["issues-dialog"], "conflict case should open readiness details")
        summary = element(tree, "issues-summary").get("text", "")
        check(summary == "3 blocker(s) · 1 warning(s) · 2 resolved diagnostic(s)", "conflicting stored bindings should add blockers")
        check(tree.has_text_containing("Kalle: Controller is bound to more than one player."), "Kalle conflict blocker missing")
        check(tree.has_text_containing("Alina: Controller is bound to more than one player."), "Alina conflict blocker missing")
        check(tree.has_text_containing("Assign at least one connected controller to play."), "no active slot blocker missing")
        check(tree.label_contains("player.card:player-kalle", "Conflicting controller binding"), "Kalle card should stay conflicted")
        check(tree.label_contains("player.card:player-alina", "Conflicting controller binding"), "Alina card should stay conflicted")
        check(tree.label_contains("play", "unavailable") and element(tree, "play").get("disabled") is True, "conflict must block Play")
        prefs = json.loads(prefs_path.read_text())
        saved = prefs.get("controller_bindings", [])
        check(len(saved) == 2, "conflicting stored bindings should not be silently dropped or rewritten")
        check({item.get("player_id") for item in saved} == {"player-kalle", "player-alina"}, "both conflicting player bindings should remain stored")
        check(all(item.get("fingerprint") == DECK_SERIAL_FINGERPRINT for item in saved), "conflict should keep the opaque fingerprint only")
    elif case == "live_port_fallback":
        check(tree.dialog_keys() == ["issues-dialog"], "port fallback case should open readiness details")
        summary = element(tree, "issues-summary").get("text", "")
        check(summary == "0 blocker(s) · 2 warning(s) · 2 resolved diagnostic(s)", "port fallback should warn without blocking")
        check(tree.has_text_containing("lower-confidence USB port + model fallback"), "port fallback warning missing")
        check(tree.label_contains("player.card:player-kalle", "8BitDo Ultimate"), "Kalle should remember the port-bound controller")
        check(tree.label_contains("player.card:player-kalle", "Connected"), "port-bound controller should be connected")
        check(tree.label_contains("player.card:player-alina", "No controller assigned"), "unbound second player should stay unassigned")
        check("unavailable" not in element(tree, "play").get("label", ""), "port fallback warning must not block Play")
        check("1 connected" in element(tree, "issues-controllers").get("text", ""), "issues should summarize connected controllers")
        prefs = json.loads(prefs_path.read_text())
        saved = prefs.get("controller_bindings", [])
        check(len(saved) == 1, "port fallback should persist one binding")
        check(saved[0].get("fingerprint_kind") == "port" and saved[0].get("fingerprint") == PORT_FINGERPRINT, "port fallback should persist kind and opaque fingerprint")
        check(saved[0].get("label") == "8BitDo Ultimate", "friendly label should persist for disconnected port fallback")
        check("usb-6-1" not in prefs_path.read_text(), "raw USB path must not be persisted")
    elif case == "live_ambiguous":
        check(tree.dialog_keys() == ["issues-dialog"], "ambiguous case should open readiness details")
        summary = element(tree, "issues-summary").get("text", "")
        check(summary == "1 blocker(s) · 2 warning(s) · 2 resolved diagnostic(s)", "ambiguous controllers should warn and require deliberate capture")
        check(tree.has_text_containing("2 controller(s) cannot be told apart by identity"), "ambiguous controller warning missing")
        check(tree.label_contains("player.card:player-kalle", "No controller assigned"), "Kalle must not be auto-bound to an ambiguous controller")
        check(tree.label_contains("player.card:player-alina", "No controller assigned"), "Alina must not be auto-bound to an ambiguous controller")
        check(tree.label_contains("play", "unavailable") and element(tree, "play").get("disabled") is True, "ambiguous controllers alone must not make Play ready")
        check("2 connected" in element(tree, "issues-controllers").get("text", ""), "both ambiguous controllers should be discovered")
        prefs = json.loads(prefs_path.read_text())
        check(prefs.get("controller_bindings", []) == [], "identity-less controllers must never be persisted as bindings")
    elif case == "live_virtual_settings":
        check(tree.dialog_keys() == ["settings-dialog"], "virtual duplicate case should open Settings")
        summary = element(tree, "settings-controllers-summary").get("text", "")
        check(summary == "1 connected · 2 remembered · 1 ignored virtual · 0 issue(s)", "virtual duplicate should be counted as ignored, not connected")
        check("virtual-duplicate.json" in element(tree, "settings-controllers-source").get("text", ""), "settings should label virtual replay source")
        check(tree.has_key("settings-controllers-item:event11"), "physical controller should be listed")
        check(not tree.has_key("settings-controllers-item:event12"), "virtual duplicate must not get a second slot")
        check(tree.label_contains("player.card:player-alina", "Xbox Wireless Controller"), "Alina should use the physical controller")
        check(tree.label_contains("player.card:player-kalle", "Disconnected"), "Kalle's absent controller should stay disconnected")
    elif case == "live_virtual_logs":
        check(tree.dialog_keys() == ["logs-dialog"], "virtual duplicate logs case should open Logs")
        check(tree.has_text_containing("Ignored virtual/Steam Input controller: Steam Input Virtual Controller"), "virtual duplicate should be logged as ignored")
        check(tree.has_text_containing("Controller connected: Xbox Wireless Controller"), "physical controller should be logged")
        check(not tree.has_text_containing("connected: Steam Deck Controller"), "absent physical controller must not be connected")
        check(tree.label_contains("player.card:player-alina", "Xbox Wireless Controller"), "Alina card should remain on physical controller")
        check(tree.label_contains("player.card:player-kalle", "Disconnected"), "Kalle card should remain disconnected")
        check(not tree.has_text_containing("xbox-a1-serial"), "raw controller serials must not be logged")
    elif case == "live_play_failure":
        check(tree.has_key("session-live-failed"), "live preparation/validation failure screen missing")
        check(tree.has_text("Session failed to start"), "live failure heading missing")
        check(tree.has_key("session-live-error"), "live failure error card missing")
        check(tree.has_text_containing("stale evdev path"), "live session failure should name the stale device path")
        check(tree.has_key("session-return-lobby"), "failed live session should offer Return to lobby")
        check(tree.focused_key() == "session-return-lobby", "failed live session should focus Return to lobby")
        check(not tree.has_key("stop-session"), "failed live session must not offer an active stop action")
        check(not tree.has_key("session-running"), "failed live session must not show simulated running")
        check(not tree.has_key("footer"), "session failure screen replaces lobby footer")
        check(tree.has_text_containing("Play could not start") or tree.has_key("session-live-logs"), "failure screen should show log hint")
    elif case == "live_play_dismiss":
        check(tree.has_key("logs-dialog"), "logs dialog should open after returning from failed session")
        check(tree.has_text_containing("Session failure dismissed — returned to lobby"), "dismiss should log clean return")
        check(tree.has_text_containing("Play could not start"), "failed live Play should remain logged")
        check(not tree.has_key("session-live-failed"), "failed session screen should be dismissed")
    elif case == "live_assign_waiting":
        check(tree.dialog_keys() == ["player-details-dialog"], "live assignment waiting dialog should stay open")
        check(tree.has_key("dialog.player_details.capture_waiting"), "live assign should wait for a real button press")
        instruction = element(tree, "dialog.player_details.assign_instruction").get("text", "")
        check("Press a button on the controller for Alina" in instruction, "live assign instruction should name the player")
        check(not tree.has_key("dialog.player_details.capture_result"), "tapping a live controller status row must not fake capture")
        row = element(tree, "dialog.player_details.live_controller:event10")
        check(row.get("role") == "status", "live controller rows must be non-pressable status rows")
        check("Steam Deck Controller" in row.get("label", "") and "Unique serial" in row.get("label", ""), "live row should show friendly name and evidence")
        check("assigned to Kalle" in row.get("label", ""), "live row should show current owner")
        check(tree.has_key("dialog.player_details.live_controller:event11"), "unassigned live controller should also be listed as status only")
        focused = tree.focused_key()
        check(
            focused in ("dialog.player_details.back", "dialog.player_details.assign_cancel"),
            f"safe Back action should keep focus while waiting, got {focused!r}",
        )
        prefs = json.loads(prefs_path.read_text())
        check(len(prefs.get("controller_bindings", [])) == 1, "waiting capture must not persist a new binding")
        check((prefs_path.stat().st_mode & 0o777) == 0o600, "preseeded prefs should remain mode 0600")
    else:
        raise AssertionError(f"no live verifier for {case}")


def run_live_cases(binary: Path, out_dir: Path):
    manifest = []
    failures = []
    cases = [
        ("live_ready", "m2_live_ready", "1280x800", "copy", "m3-live.json", "remembered"),
        ("live_picker", "m2_live_picker", "1280x800", "copy", "m3-live.json", "remembered"),
        ("live_picker", "m2_live_picker", "800x600", "copy", "m3-live.json", "remembered"),
        ("live_prefs_switch", "m2_live_prefs_switch", "1280x800", "copy", "m3-live.json", "remembered"),
        ("live_refresh", "m2_live_refresh", "1280x800", "copy", "m3-live.json", "remembered"),
        ("live_open_prism", "m2_live_open_prism", "1280x800", "copy", "m3-live.json", "remembered"),
        ("live_open_prism_failure", "m2_live_open_prism_failure", "1280x800", "no_exe", "m3-live.json", "remembered"),
        ("live_invalid_prefs", "m2_live_invalid_prefs", "1280x800", "invalid_prefs", "m3-live.json", None),
        ("live_unstarted", "m2_live_unstarted", "1280x800", "copy", "m3-live.json", "remembered"),
        ("live_export", "m2_live_export", "1280x800", "export", "m3-live.json", "remembered"),
        ("live_missing_root", "m2_live_missing_root", "1280x800", "missing_root", "m3-live.json", None),
        ("live_settings_controllers", "m3_live_settings", "1280x800", "copy", "m3-live.json", "remembered"),
        ("live_hotplug_reorder", "m3_live_hotplug", "1280x800", "copy", "m3-live.json", "remembered"),
        ("live_conflict_preseed", "m3_live_conflict", "1280x800", "copy", "m3-live.json", "conflict"),
        ("live_port_fallback", "m3_live_port", "1280x800", "copy", "port-fallback.json", "port"),
        ("live_virtual_settings", "m3_live_virtual_settings", "1280x800", "copy", "virtual-duplicate.json", "virtual"),
        ("live_virtual_logs", "m3_live_virtual_logs", "1280x800", "copy", "virtual-duplicate.json", "virtual"),
        ("live_ambiguous", "m3_live_ambiguous", "1280x800", "copy", "identical-no-serial.json", "empty"),
        ("live_assign_waiting", "m3_live_assign_waiting", "1280x800", "copy", "m3-live.json", "kalle_only"),
        ("live_play_failure", "m5_live_play_failure", "1280x800", "copy", "missing-node.json", "remembered"),
        ("live_play_dismiss", "m5_live_play_dismiss", "1280x800", "copy", "missing-node.json", "remembered"),
    ]
    with tempfile.TemporaryDirectory(prefix="decksplit-m3-live-") as temp:
        base = Path(temp)
        empty_fixture = base / "empty-controller-fixture.json"
        empty_fixture.write_text(
            json.dumps(
                {
                    "schema_version": 1,
                    "name": "No controllers connected during hotplug replay",
                    "devices": [],
                },
                indent=2,
            )
            + "\n"
        )
        for case, script_name, size, mode, fixture_name, preseed in cases:
            stem = f"{case}-{size}"
            root = base / stem
            controller_dir = base / f"{stem}-controllers"
            controller_dir.mkdir()
            controller_fixture = controller_dir / fixture_name
            if fixture_name == "missing-node.json":
                fixture = json.loads((CONTROLLER_FIXTURES / "m3-live.json").read_text())
                fixture["name"] = "Missing device node for deterministic session failure"
                for device in fixture["devices"]:
                    if device["node"] == "event10":
                        device["node"] = "decksplit-missing-event"
                controller_fixture.write_text(json.dumps(fixture, indent=2) + "\n")
            else:
                shutil.copyfile(CONTROLLER_FIXTURES / fixture_name, controller_fixture)
            png = out_dir / f"{stem}.png"
            tree_path = out_dir / f"{stem}.json"
            legacy_before = None
            exe_before = None
            invalid_before = None
            if mode != "missing_root":
                shutil.copytree(FIXTURE_ROOT, root)
                legacy_before = (root / "decksplit-v4.json").read_bytes()
                if (root / "PrismLauncher/PrismLauncher").exists():
                    exe_before = (root / "PrismLauncher/PrismLauncher").read_bytes()
            if mode == "export":
                instance = root / "PrismLauncher/instances/fabulously-optimized-copy"
                (instance / "minecraft/config").mkdir(parents=True)
                (instance / "minecraft/config/demo.txt").write_text("exported config\n")
                (instance / "minecraft/mods").mkdir(parents=True)
                (instance / "minecraft/mods/base.jar").write_text("indexed jar\n")
                (instance / "mrpack").mkdir(parents=True)
                (instance / "mrpack/modrinth.index.json").write_text(
                    json.dumps(
                        {
                            "formatVersion": 1,
                            "game": "minecraft",
                            "versionId": "26.1-export",
                            "name": "Fabulously Optimized",
                            "files": [
                                {
                                    "path": "mods/base.jar",
                                    "hashes": {"sha512": "00"},
                                    "env": {"client": True, "server": False},
                                    "downloads": ["https://example.invalid/base.jar"],
                                }
                            ],
                            "dependencies": {"minecraft": "26.1", "fabric-loader": "0.17.3"},
                        }
                    )
                    + "\n"
                )
            if mode == "no_exe":
                (root / "PrismLauncher/PrismLauncher").unlink()
                exe_before = None
            if mode == "invalid_prefs":
                invalid_before = b'{"schema_version": 2}\n'
                (root / "decksplit-native.json").write_bytes(invalid_before)
            if preseed is not None:
                write_live_prefs(root, preseed)

            script = SCRIPTS / f"{script_name}.json"
            cmd = [
                str(binary),
                "--root",
                str(root),
                "--controllers-fixture",
                str(controller_fixture),
                "--runtime-display",
                "direct",
                "--no-prism-install",
                "--size",
                size,
                "--scale",
                "1",
                "--snap",
                str(png),
                "--tree",
                str(tree_path),
                "--at",
                "mark:end",
                "--realtime",
                "--script",
                str(script),
            ]
            try:
                if case == "live_refresh":
                    proc = subprocess.Popen(
                        cmd, cwd=ROOT, text=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE
                    )
                    time.sleep(0.6)
                    instance = root / "PrismLauncher/instances/new-base-pack"
                    instance.mkdir(parents=True)
                    (instance / "instance.cfg").write_text("[General]\nname=New Base Pack\n")
                    (instance / "mmc-pack.json").write_text(
                        '{"components":[{"uid":"net.minecraft","version":"1.20.1"},'
                        '{"uid":"net.fabricmc.fabric-loader","version":"0.15.0"}]}'
                    )
                    stdout, stderr = proc.communicate(timeout=30)
                    result = subprocess.CompletedProcess(cmd, proc.returncode, stdout, stderr)
                elif case == "live_hotplug_reorder":
                    proc = subprocess.Popen(
                        cmd, cwd=ROOT, text=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE
                    )
                    start = time.monotonic()

                    def replace_at(seconds: float, source: Path) -> None:
                        remaining = start + seconds - time.monotonic()
                        if remaining > 0:
                            time.sleep(remaining)
                        replace_fixture_file(controller_fixture, source)

                    replace_at(0.8, CONTROLLER_FIXTURES / "reordered-reconnect.json")
                    replace_at(1.7, empty_fixture)
                    replace_at(2.6, CONTROLLER_FIXTURES / "reordered-reconnect.json")
                    stdout, stderr = proc.communicate(timeout=30)
                    result = subprocess.CompletedProcess(cmd, proc.returncode, stdout, stderr)
                else:
                    result = subprocess.run(cmd, cwd=ROOT, text=True, capture_output=True, timeout=30)
                if result.returncode != 0:
                    raise AssertionError(f"exit {result.returncode}: {result.stderr.strip()[-400:]}")
                tree = Tree(tree_path)
                expected = [float(v) for v in size.split("x")]
                check(tree.viewport == expected, f"viewport {tree.viewport} != {expected}")
                check(tree.scale == 1.0, f"expected exact-pixel scale 1, got {tree.scale}")
                verify_live(case, tree, root, legacy_before, exe_before, invalid_before)
            except (AssertionError, subprocess.TimeoutExpired) as error:
                failures.append((stem, str(error)))
                print(f"FAIL {stem}: {error}")
                continue
            manifest.append(
                {
                    "case": case,
                    "scene": "(live)",
                    "size": size,
                    "png": str(png.relative_to(ROOT)),
                    "tree": str(tree_path.relative_to(ROOT)),
                }
            )
            print(f"PASS {stem}")
    return manifest, failures
