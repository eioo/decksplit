#!/usr/bin/env python3
"""Run DeckSplit's scripted headless interaction checks.

Fixture scenes use `--scene` with deterministic state and no I/O. M2 catalog scenes
preview live states synthetically; live checks copy `fixtures/prism-root` to a
temporary directory and drive the real `--root` catalog worker, refresh and
preference persistence without touching the repository fixture.

Usage:
    python3 scripts/headless/run.py [--bin target/debug/decksplit-app] [--out artifacts/m2/final/scripts]
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SCRIPTS = Path(__file__).resolve().parent
FIXTURE_ROOT = ROOT / "fixtures/prism-root"


def dir_digest(path: Path) -> dict[str, str]:
    entries: dict[str, str] = {}
    for item in sorted(path.rglob("*")):
        rel = str(item.relative_to(path))
        if item.is_symlink():
            entries[rel] = "symlink:" + os.readlink(item)
        elif item.is_file():
            entries[rel] = hashlib.sha256(item.read_bytes()).hexdigest()
    return entries


class Tree:
    def __init__(self, path: Path) -> None:
        self.raw = json.loads(path.read_text())
        self.elements = self.raw["elements"]
        self.viewport = self.raw["viewport"]
        self.scale = self.raw["scale"]

    def element(self, key: str):
        for element in self.elements:
            if element.get("key") == key:
                return element
        return None

    def has_key(self, key: str) -> bool:
        return self.element(key) is not None

    def focused_key(self):
        for element in self.elements:
            if element.get("focused"):
                return element.get("key")
        return None

    def text_matches(self, predicate) -> bool:
        return any(predicate(element.get("text", "")) for element in self.elements if element.get("text"))

    def has_text(self, text: str) -> bool:
        return self.text_matches(lambda value: value == text)

    def has_text_containing(self, needle: str) -> bool:
        return self.text_matches(lambda value: needle in value)

    def dialog_keys(self):
        return [element.get("key") for element in self.elements if element.get("role") == "dialog"]

    def label_contains(self, key: str, needle: str) -> bool:
        element = self.element(key)
        return element is not None and needle in element.get("label", "")


def assert_true(condition: bool, message: str) -> None:
    if not condition:
        raise AssertionError(message)


def element(tree: Tree, key: str):
    found = tree.element(key)
    assert_true(found is not None, f"missing element key {key!r}")
    return found


def check(condition: bool, message: str) -> None:
    assert_true(condition, message)


def text_of(el) -> str:
    return el.get("text") or el.get("label") or ""


def rect_of(tree: Tree, key: str):
    return element(tree, key)["rect"]


def verify(name: str, tree: Tree) -> None:
    if name == "pack_select":
        title = element(tree, "pack-title")
        check(title.get("text") == "Tekkit", "pack strip should show Tekkit")
        subtitle = element(tree, "pack-subtitle")
        check(subtitle.get("text") == "Minecraft 1.21.1 · NeoForge", "pack metadata should update")
        check(tree.dialog_keys() == [], "pack picker should close after selection")
        check(tree.focused_key() == "pack.change", "focus should return to Change after picking")
        check(not tree.has_text_containing("Stable ID: tekkit-main"), "stable ID must not appear on the normal lobby")
        check(tree.label_contains("play", "fixture simulation only"), "Play must remain enabled for advisory warning")
        check("unavailable" not in element(tree, "play").get("label", ""), "Controlify warning must not block Play")
    elif name == "pack_select_duplicate_id":
        check(element(tree, "pack-title").get("text") == "Fabulously Optimized", "duplicate display name expected")
        check(element(tree, "pack-subtitle").get("text") == "Minecraft 26.1 · Fabric", "selected copy metadata should update")
        check(tree.dialog_keys() == [], "pack picker should close after selecting duplicate")
        check(tree.focused_key() == "pack.change", "focus should return to Change")
        check(not tree.has_key("footer-warning"), "resolved duplicate-name note should be diagnostic, not footer warning")
        check("unavailable" not in element(tree, "play").get("label", ""), "resolved duplicate must not block Play")
    elif name == "pack_picker_duplicate":
        check(tree.dialog_keys() == ["pack-dialog"], "pack picker should be open")
        copy_el = element(tree, "dialog.pack_picker.pick:fabulously-optimized-copy")
        check("stable ID fabulously-optimized-copy" in copy_el.get("label", ""), "duplicate item accessible label must disambiguate")
        check(tree.has_text("Stable ID: fabulously-optimized-copy"), "duplicate item must show distinguishing stable ID")
        check(tree.focused_key() == "dialog.pack_picker.pick:fabulously-optimized-main", "selected pack should be focused")
    elif name == "layout_left_right":
        check(element(tree, "layout-resolved").get("text") == "Left / right", "layout summary should show Left / right")
        check(element(tree, "layout:left_right").get("label") == "Layout: Left / right, selected", "layout should be selected")
        check(tree.focused_key() == "layout:left_right", "keyboard Enter should keep focus on layout")
        k = element(tree, "preview.region:player-kalle")
        a = element(tree, "preview.region:player-alina")
        check("left region" in k.get("label", ""), "Kalle should be in left region")
        check("right region" in a.get("label", ""), "Alina should be in right region")
        kr, ar = k["rect"], a["rect"]
        check(kr[0] < ar[0], "left/right regions should be horizontally ordered")
        check(abs(kr[1] - ar[1]) < 1.0, "left/right regions should share top edge")
        check(abs(kr[2] - ar[2]) < 1.0, "left/right regions should have equal width")
    elif name == "layout_focus_only":
        check(tree.focused_key() == "layout:left_right", "focus should be on Left / right")
        check(element(tree, "layout-resolved").get("text") == "Automatic · Top / bottom", "focus alone must not change selection")
        check(element(tree, "layout:automatic").get("label") == "Layout: Automatic, selected", "Automatic should remain selected")
        check("selected" not in element(tree, "layout:left_right").get("label", ""), "focused layout must not look selected")
    elif name == "compact_focus_layout":
        check(tree.viewport == [800.0, 600.0], "compact viewport should be 800x600 logical")
        check(element(tree, "layout-resolved").get("text") == "Left / right", "layout summary should show Left / right")
        check(tree.focused_key() == "layout:left_right", "focus should stay on layout:left_right")
        rect = element(tree, "layout:left_right")["rect"]
        viewport = element(tree, "lobby-scroll")["rect"]
        check(viewport[1] <= rect[1], "focused compact control should scroll below the header")
        check(rect[1] + rect[3] <= viewport[1] + viewport[3], "focused compact control should scroll inside the viewport")
        check(rect[0] >= 0 and rect[0] + rect[2] <= 800, "focused compact control should not clip horizontally")
    elif name == "server_invalid":
        check(tree.dialog_keys() == ["connection-dialog"], "connection dialog should be open")
        server = element(tree, "dialog.connection.input")
        check(server.get("text") == "bad host", "typed draft text should be present")
        error = element(tree, "dialog.connection.error")
        check(error.get("role") == "alert", "invalid server error should be an alert")
        check("must not contain spaces" in error.get("text", ""), "invalid server reason missing")
        apply = element(tree, "dialog.connection.apply")
        check(apply.get("disabled") is True, "invalid draft must disable Apply")
        check("unavailable" in apply.get("label", ""), "disabled Apply should expose reason")
        check(element(tree, "connection-title").get("text") == "192.168.1.20:25565", "draft edit must not mutate committed server")
    elif name == "server_cancel":
        check(tree.dialog_keys() == [], "Cancel should close connection dialog")
        check(element(tree, "connection-title").get("text") == "192.168.1.20:25565", "Cancel must retain previous server")
        check(tree.focused_key() == "connection.open", "focus should restore to connection opener")
        check(not tree.has_key("dialog.connection.error"), "error should be gone after cancel")
    elif name == "server_valid":
        check(tree.dialog_keys() == ["connection-dialog"], "connection dialog should be open")
        server = element(tree, "dialog.connection.input")
        check(server.get("text") == "192.168.1.50:25565", "valid endpoint draft should be present")
        helper = element(tree, "dialog.connection.helper")
        check(helper.get("role") == "status", "valid helper should be status")
        check("Valid endpoint shape" in helper.get("text", ""), "valid helper text missing")
        apply = element(tree, "dialog.connection.apply")
        check(apply.get("role") == "button" and not apply.get("disabled"), "Apply should be enabled for valid draft")
        check(apply.get("label") in ("Apply", "", None), "enabled Apply should be a labelled button")
        check(element(tree, "connection-title").get("text") == "192.168.1.20:25565", "draft must not commit until Apply")
    elif name == "server_valid_apply":
        check(tree.dialog_keys() == [], "Apply should close connection dialog")
        check(element(tree, "connection-title").get("text") == "192.168.1.50:25565", "committed server should update")
        check(tree.focused_key() == "connection.open", "focus should restore to connection opener")
        check(tree.has_text("Ready to simulate"), "valid connection keeps Play ready")
    elif name == "server_lan_apply":
        check(tree.dialog_keys() == [], "Apply should close connection dialog")
        check(element(tree, "connection-title").get("text") == "Local network", "LAN should clear server override")
        check(tree.has_text("Manual LAN · no server address forced"), "LAN row should explain no forced server")
        check(tree.focused_key() == "connection.open", "focus should restore to connection opener")
    elif name == "assignment_cancel":
        check(tree.has_key("logs-dialog"), "logs dialog should be open")
        check(tree.has_text("Controller assignment cancelled"), "cancel should be logged")
        check(tree.label_contains("player.card:player-alina", "Xbox Wireless Controller"), "Alina controller must remain unchanged")
        check(not tree.has_text_containing("Assigned 8BitDo Ultimate to Alina"), "cancel must not assign controller")
        check(not tree.has_key("player-details-dialog"), "player details should close")
    elif name == "assignment_confirm":
        check(tree.has_key("logs-dialog"), "logs dialog should be open")
        check(tree.has_text("Assigned 8BitDo Ultimate to Alina (remembered)"), "confirm should log assignment")
        check(tree.label_contains("player.card:player-alina", "8BitDo Ultimate"), "Alina card should show new controller")
        check(tree.label_contains("player.card:player-alina", "Connected"), "Alina should remain connected")
        check(not tree.has_key("player-details-dialog"), "details dialog should close after confirm")
    elif name == "assignment_conflict_confirm":
        check(tree.dialog_keys() == ["player-details-dialog"], "conflict must keep player details open")
        error = element(tree, "dialog.player_details.error")
        check(error.get("role") == "alert", "conflict error should be an alert")
        check("already assigned to Alina" in error.get("text", ""), "conflict error should name current owner")
        check(tree.has_key("dialog.player_details.move"), "explicit move action should be offered")
        check(tree.has_key("dialog.player_details.capture_result"), "captured controller summary should be visible")
        check(not tree.label_contains("player.card:player-kalle", "Xbox Wireless Controller"), "silent reassign must not happen")
    elif name == "assignment_conflict_move":
        check(tree.has_key("logs-dialog"), "logs dialog should be open")
        check(tree.has_text("Assigned Xbox Wireless Controller to Kalle (remembered)"), "move should be logged")
        check(tree.label_contains("player.card:player-kalle", "Xbox Wireless Controller"), "Kalle should now own Xbox controller")
        check(tree.label_contains("player.card:player-alina", "No controller assigned"), "Alina previous controller should be removed")
        check(not tree.has_key("player-details-dialog"), "details dialog should close after move")
    elif name == "ambiguous_capture":
        check(tree.dialog_keys() == ["player-details-dialog"], "assignment dialog should stay open")
        check(tree.has_key("dialog.player_details.capture_result"), "capture result should be visible")
        check(tree.has_text_containing("assigned for this session only"), "session-only scope must be explained")
        check(tree.has_text_containing("No reliable serial — ambiguous"), "ambiguous identity must stay visible")
        check(tree.focused_key() == "dialog.player_details.confirm", "confirm should receive focus after capture")
    elif name == "ambiguous_session_only":
        check(tree.has_key("logs-dialog"), "logs dialog should be open")
        check(tree.has_text("Assigned Xbox Wireless Controller to Kalle (this session only)"), "log should say session only")
        check(tree.label_contains("player.card:player-kalle", "Connected · session only"), "Kalle card should show session-only status")
        check(tree.label_contains("player.card:player-alina", "No controller assigned"), "other identical controller must stay unassigned")
        check(not tree.has_key("player-details-dialog"), "assignment dialog should close after confirm")
    elif name == "swap_confirm":
        check(tree.dialog_keys() == [], "swap confirmation should close after confirm")
        check(tree.focused_key() == "player.card:player-kalle", "focus should restore to same PlayerId card despite new position")
        k = element(tree, "preview.region:player-kalle")
        a = element(tree, "preview.region:player-alina")
        check("Player 2, Kalle" in k.get("label", ""), "Kalle should now be Player 2")
        check("Player 1, Alina" in a.get("label", ""), "Alina should now be Player 1")
        check(kr_top := k["rect"][1] > a["rect"][1], "Kalle should occupy bottom region after swap")
        check(k.get("fill") == "#223545ff", "Kalle blue tint must stay attached to PlayerId")
        check(a.get("fill") == "#352b42ff", "Alina violet tint must stay attached to PlayerId")
        check(tree.label_contains("player.card:player-kalle", "Steam Deck Controller"), "swap must not change Kalle controller")
        check(tree.label_contains("player.card:player-alina", "Xbox Wireless Controller"), "swap must not change Alina controller")
    elif name == "swap_escape_back":
        check(tree.dialog_keys() == [], "three Escape presses should return to lobby from subviews")
        check(tree.focused_key() == "player.card:player-kalle", "focus should return to opener card")
        k = element(tree, "preview.region:player-kalle")
        a = element(tree, "preview.region:player-alina")
        check("Player 1, Kalle" in k.get("label", ""), "cancel must not swap Kalle")
        check("Player 2, Alina" in a.get("label", ""), "cancel must not swap Alina")
    elif name == "join_add_assign":
        check(tree.dialog_keys() == [], "assignment confirm should close join and details dialogs")
        check(tree.focused_key() == "player.join", "focus should return to join opener")
        check(tree.has_key("player.card:player-extra-3"), "new fixture player card should exist")
        check(tree.label_contains("player.card:player-extra-3", "8BitDo Ultimate"), "new player should have assigned controller")
        check(tree.has_key("preview.region:player-extra-3"), "new active player should appear in preview")
        check(element(tree, "layout-resolved").get("text") == "Automatic · large left, two stacked right", "3-player automatic resolution should update")
        check(element(tree, "players-count").get("text") == "3 players", "count should reflect 3 active players")
    elif name == "join_cap":
        check(tree.dialog_keys() == ["join-dialog"], "join dialog should stay open")
        add = element(tree, "dialog.join.add_player")
        check(add.get("disabled") is True, "Add player must disable at four players")
        check("unavailable" in add.get("label", ""), "disabled Add player should state limit")
        check(tree.has_key("dialog.join.pick:player-extra-3"), "Player 3 should be waiting")
        check(tree.has_key("dialog.join.pick:player-extra-4"), "Player 4 should be waiting")
        summary = element(tree, "dialog.join.summary")
        check(summary.get("text") == "2 active · 4 in lobby · 1 controller(s) available", "join summary should reflect roster/controller counts")
    elif name == "settings_reset":
        check(tree.dialog_keys() == [], "reset fixture should close settings and restore lobby")
        check(element(tree, "pack-title").get("text") == "Fabulously Optimized", "default pack should be restored")
        check(tree.focused_key() == "player.card:player-kalle", "reset should restore deterministic initial focus")
        check(tree.has_text("Ready to simulate"), "default readiness missing")
        check(tree.label_contains("player.card:player-kalle", "Steam Deck Controller"), "default roster should be restored")
    elif name == "settings_reconnect":
        check(tree.dialog_keys() == [], "settings Done should close modal")
        check(tree.label_contains("player.card:player-alina", "Xbox Wireless Controller"), "reconnected controller should be present")
        check(tree.label_contains("player.card:player-alina", "Connected"), "Alina should be connected after fixture reconnect")
        check(tree.has_key("preview.region:player-alina"), "Alina should rejoin active preview")
        check(not tree.has_key("footer-warning"), "disconnected warning should clear after reconnect")
        check(element(tree, "players-count").get("text") == "2 players", "count should show two active players")
    elif name == "menu_logs":
        check(tree.dialog_keys() == ["logs-dialog"], "menu Settings -> Tab -> Enter should open Logs")
        check(tree.has_text_containing("Fixture lobby initialized"), "fixture log entry missing")
    elif name == "logs_clear":
        check(tree.dialog_keys() == ["logs-dialog"], "logs dialog should stay open")
        check(tree.has_text("Log cleared."), "Clear log should replace entries with cleared marker")
    elif name == "about_modal":
        check(tree.dialog_keys() == ["about-dialog"], "About dialog should open from settings menu")
        check(tree.has_text_containing("Rune, pinned git rev 711cf8162f4dd167c7c3a6d05b51ddc24c245e5d"), "Rune pin should be shown")
        check(tree.has_text_containing("M2 — read-only Prism catalog"), "M2 milestone should be shown")
        check(tree.has_text_containing("Read-only discovery of PrismLauncher/instances"), "M2 read-only Prism note missing")
        check(tree.has_key("about-details-scroll"), "About details should be scrollable on compact viewports")
    elif name == "open_prism":
        check(tree.dialog_keys() == ["open-prism-dialog"], "Open Prism should open fixture explanation")
        check(tree.has_text_containing("Prism Launcher was not opened"), "Open Prism must state simulation")
        check(tree.focused_key() == "dialog.open_prism.close", "safe Close should be focused")
        check(not tree.has_key("session-running"), "Open Prism must not start anything")
    elif name == "escape_closes_modal":
        check(tree.dialog_keys() == [], "Escape must close the pack picker")
        check(tree.focused_key() == "pack.change", "Escape should restore pack Change opener")
        check(tree.has_key("pack-title"), "lobby should be restored")
    elif name == "escape_restores_region_opener":
        check(tree.dialog_keys() == [], "Escape must close player details")
        check(tree.focused_key() == "preview.region:player-alina", "focus should restore to region opener")
    elif name == "escape_assign_subview":
        check(tree.dialog_keys() == ["player-details-dialog"], "Escape from assign subview should return to details main, not lobby")
        check(tree.focused_key() == "dialog.player_details.assign", "focus should return to Assign action")
        check(tree.has_text("Change controller"), "details main subview should be visible")
    elif name == "details_from_region":
        check(tree.dialog_keys() == ["player-details-dialog"], "activating preview region should open details")
        check(tree.has_text("Alina"), "details should belong to activated region player")
        check(element(tree, "dialog.player_details.position").get("text") == "Player 2 · active output slot of 2", "details should name output position")
        check(tree.focused_key() == "dialog.player_details.assign", "details should focus Assign controller")
    elif name == "player_unassign":
        check(tree.dialog_keys() == [], "unassign should close details")
        check(tree.focused_key() == "player.card:player-kalle", "focus should restore to card")
        check(tree.label_contains("player.card:player-kalle", "No controller assigned"), "Kalle should become unassigned")
        check(not tree.has_key("preview.region:player-kalle"), "Kalle should leave active preview")
        check(tree.has_key("preview.region:player-alina"), "Alina should remain active")
        check(tree.has_key("player.join"), "join affordance remains available")
    elif name == "details_keyboard_focus":
        check(tree.dialog_keys() == ["player-details-dialog"], "keyboard activation should open details")
        check(tree.focused_key() == "dialog.player_details.assign", "Assign controller should receive focus")
        focused = element(tree, "dialog.player_details.assign")
        check(focused.get("focusVisible") is True, "keyboard-opened details should show visible focus")
    elif name == "details_scroll_unassign":
        check(tree.dialog_keys() == ["player-details-dialog"], "details dialog should remain open")
        check(tree.focused_key() == "dialog.player_details.unassign", "focus should move to Unassign controller")
        rect = element(tree, "dialog.player_details.unassign")["rect"]
        body = element(tree, "dialog.player_details.body")["rect"]
        check(rect[1] >= body[1] - 1.0, "focused Unassign row should scroll into body viewport")
        check(rect[1] + rect[3] <= body[1] + body[3] + 1.0, "focused Unassign row should be fully visible in body scroll")
        done = element(tree, "dialog.player_details.done")["rect"]
        check(done[1] + done[3] <= 600.0, "anchored Close action should remain inside compact viewport")
    elif name == "directional_focus":
        check(tree.dialog_keys() == [], "arrow navigation must not open dialogs")
        check(tree.focused_key() == "player.join", "ArrowRight then ArrowDown should reach Add player deterministically")
        check(element(tree, "layout-resolved").get("text") == "Automatic · Top / bottom", "focus movement must not change selection")
        check(tree.has_key("player.card:player-kalle") and tree.has_key("player.card:player-alina"), "both cards remain present")
    elif name == "modal_focus_trap":
        check(tree.dialog_keys() == ["pack-dialog"], "modal should remain open")
        focused = tree.focused_key()
        check(focused is not None and focused.startswith("dialog.pack_picker."), f"Tab must stay trapped in modal, got {focused}")
    elif name == "issues_duplicate":
        check(tree.dialog_keys() == ["issues-dialog"], "details dialog should open")
        check(element(tree, "issues-summary").get("text") == "0 blocker(s) · 0 warning(s) · 1 resolved diagnostic(s)", "resolved duplicate should be diagnostic")
        check(tree.has_text_containing("using stable ID fabulously-optimized-main"), "diagnostic should name stable ID")
        check(tree.has_text("Output reference: 1280×800 · slot 1: 1280×400 at 0,0 · slot 2: 1280×400 at 0,400"), "geometry details missing")
    elif name == "issues_warning":
        check(tree.dialog_keys() == ["issues-dialog"], "details dialog should open")
        check(element(tree, "issues-summary").get("text") == "0 blocker(s) · 1 warning(s) · 0 resolved diagnostic(s)", "Controlify should be advisory warning")
        check(tree.has_text_containing("Controlify was not detected"), "Controlify warning missing from details")
        check("unavailable" not in element(tree, "play").get("label", ""), "advisory warning must not block Play")
    elif name == "no_packs_blocked":
        check(tree.dialog_keys() == ["issues-dialog"], "details should open for blocked state")
        check(tree.has_text_containing("No base Minecraft instance found"), "empty catalog blocker missing")
        check(not tree.has_key("session-running"), "no session may start without packs")
        check(not tree.has_key("session-failed"), "blocked Play must stay in lobby")
        check(tree.label_contains("play", "unavailable"), "disabled Play should expose blocker reason")
        check(element(tree, "play").get("disabled") is True, "Play should be disabled without packs")
    elif name == "play_running":
        check(tree.has_key("session-running"), "simulated running screen missing")
        check(tree.has_text("SIMULATED SESSION — NO GAME LAUNCHED"), "simulation banner missing")
        check(tree.has_text("Running fixture session"), "running heading missing")
        check(tree.has_key("stop-session"), "stop action missing")
        check(tree.focused_key() == "stop-session", "stop should receive focus on session start")
        check(tree.has_key("session.region:player-kalle") and tree.has_key("session.region:player-alina"), "session layout preview missing")
        check(not tree.has_key("session-failed"), "running screen must not be failed")
        check(not tree.has_key("footer"), "lobby footer should not remain under session screen")
        check(tree.has_key("fixture-indicator"), "fixture indicator should remain visible")
    elif name == "play_stop":
        check(tree.has_key("logs-dialog"), "logs dialog should be open")
        check(tree.has_text_containing("Play requested — FIXTURE SIMULATION started"), "Play simulation should be logged")
        check(tree.has_text("Left simulated session — returned to lobby"), "stop should be logged")
        check(not tree.has_key("session-running"), "stop should return to lobby")
    elif name == "play_failure":
        check(tree.has_key("session-failed"), "simulated failure screen missing")
        check(tree.has_text("SIMULATED FAILURE — NO GAME LAUNCHED"), "failure simulation banner missing")
        check(tree.has_text_containing("simulated, no process launched"), "failure must state it is simulated")
        check(tree.has_key("retry-session") and tree.has_key("dismiss-failure"), "failure actions missing")
        check(tree.focused_key() == "retry-session", "retry should receive focus on failure")
        check(not tree.has_key("session-running"), "failure must not show running")
    elif name == "retry_failure":
        check(tree.has_key("session-running"), "retry should reach simulated running")
        check(tree.has_text("SIMULATED SESSION — NO GAME LAUNCHED"), "simulation banner missing after retry")
        check(not tree.has_key("session-failed"), "failure screen should be gone after retry")
        check(tree.focused_key() == "stop-session", "stop should receive focus after retry")
    elif name == "escape_stops_session":
        check(tree.has_key("logs-dialog"), "logs dialog should be open")
        check(tree.has_text("Left simulated session — returned to lobby"), "Escape must stop simulated session")
        check(tree.has_text_containing("Play requested — FIXTURE SIMULATION started"), "Play should have started first")
        check(not tree.has_key("session-running"), "lobby should be restored after Escape")
    elif name == "dismiss_failure":
        check(tree.dialog_keys() == [], "dismiss should return to lobby without modal")
        check(not tree.has_key("session-failed"), "failure screen should close")
        check(tree.focused_key() == "play", "focus should return to Play in lobby")
        check(tree.has_key("footer"), "lobby footer should be restored")
    elif name == "catalog_open_prism_preview":
        check(tree.dialog_keys() == ["open-prism-dialog"], "synthetic Open Prism preview should open")
        check(tree.has_text_containing("Open Prism starts only the detected portable Prism Launcher executable"), "live Open Prism safety text missing")
        check(element(tree, "open-prism-root").get("text") == "/home/deck/partydeck-minecraft", "Open Prism should show managed root")
        check(element(tree, "open-prism-executable").get("text") == "/home/deck/partydeck-minecraft/PrismLauncher/PrismLauncher", "Open Prism should show detected executable path")
        check(not tree.has_key("session-running"), "Open Prism must not start a session or game")
        check(tree.has_key("catalog-indicator") and not tree.has_key("fixture-indicator"), "live catalog indicator should replace fixture indicator")
    elif name == "catalog_picker_status":
        check(tree.dialog_keys() == ["pack-dialog"], "catalog pack picker should be open")
        root_text = element(tree, "dialog.pack_picker.catalog_root").get("text", "")
        check("/home/deck/partydeck-minecraft" in root_text, "picker should show catalog root")
        check(tree.has_key("dialog.pack_picker.refresh"), "picker should offer Refresh")
        check(element(tree, "dialog.pack_picker.catalog_summary").get("text", "").startswith("Prism catalog ready · 3 base packs"), "picker catalog summary missing")
        check(tree.has_text("Stable ID: fabulously-optimized-main"), "duplicate stable ID main should be shown intact")
        check(tree.has_text("Stable ID: fabulously-optimized-copy"), "duplicate stable ID copy should be shown intact")
        check(tree.has_text("Controlify: unknown"), "unknown Controlify status should be labeled in live catalog")
        check(not tree.has_key("dialog.pack_picker.pick:decksplit-generated-1"), "generated player clone must not be listed")
        check(not tree.has_key("dialog.pack_picker.pick:legacy-player-pack"), "legacy generated clone must not be listed")
    elif name == "catalog_missing_root_blocked":
        check(tree.dialog_keys() == ["issues-dialog"], "details should open for missing root")
        check(tree.has_text_containing("Prism root not found at /home/deck/partydeck-minecraft"), "missing root blocker missing")
        check(element(tree, "issues-catalog-root").get("text", "").startswith("Catalog root: /home/deck/partydeck-minecraft"), "issues should include catalog root")
        check("Prism root not found" in element(tree, "issues-catalog-status").get("text", ""), "issues should include catalog status")
        check(tree.label_contains("play", "unavailable") and element(tree, "play").get("disabled") is True, "Play must be disabled while root is missing")
    elif name == "catalog_invalid_blocked":
        check(tree.dialog_keys() == ["issues-dialog"], "details should open for scan error")
        check(tree.has_text_containing("Prism catalog scan failed: Cannot read"), "scan error blocker missing")
        check(tree.label_contains("play", "unavailable") and element(tree, "play").get("disabled") is True, "Play must be disabled on catalog error")
        check(element(tree, "catalog-summary").get("text", "").startswith("Prism catalog unavailable"), "catalog error status missing")
    elif name == "catalog_loading_blocked":
        check(tree.dialog_keys() == ["issues-dialog"], "details should open while loading")
        check(tree.has_text_containing("Prism catalog is scanning"), "loading blocker missing")
        check(tree.label_contains("play", "unavailable") and element(tree, "play").get("disabled") is True, "Play must be disabled while loading")
        check(tree.has_text("Scanning read-only Prism catalog…"), "loading status summary missing")
    elif name == "catalog_stale_details":
        check(tree.dialog_keys() == ["issues-dialog"], "details should open for stale catalog")
        check(tree.has_text_containing("Saved last pack ID \"old-removed-pack\" was not found"), "stale last-pack warning missing")
        check(tree.has_text_containing("Prism catalog: invalid-json: missing instance.cfg"), "skipped invalid instance diagnostic missing")
        check(tree.has_text_containing("Controlify status is unknown"), "unknown Controlify warning missing")
        check(tree.has_key("catalog-stale") and tree.has_key("catalog-issues"), "status row should surface stale and issue details")
        check("Prism catalog ready" in element(tree, "issues-catalog-status").get("text", ""), "stale catalog should still report ready")
        check("unavailable" not in element(tree, "play").get("label", ""), "stale catalog must not block Play")
    elif name == "catalog_prefs_error_details":
        check(tree.dialog_keys() == ["issues-dialog"], "details should open for prefs error")
        check(tree.has_text_containing("Native preferences: Invalid preferences JSON"), "prefs error warning missing from details")
        check("existing file protected" in element(tree, "issues-prefs").get("text", ""), "prefs diagnostics should explain file protection")
        check("existing file protected" in element(tree, "catalog-prefs").get("text", ""), "status row should explain prefs error")
        check("unavailable" not in element(tree, "play").get("label", ""), "prefs error must not block Play or catalog")
    elif name == "catalog_settings_live":
        check(tree.dialog_keys() == ["settings-dialog"], "synthetic catalog Settings should open")
        check(tree.has_key("settings-catalog"), "Settings should include Prism catalog card")
        check("/home/deck/partydeck-minecraft" in element(tree, "settings-catalog-root").get("text", ""), "Settings card should show catalog root")
        check("Prism catalog ready" in element(tree, "settings-catalog-summary").get("text", ""), "Settings card should show catalog summary")
        check("Loaded · last pack fabulously-optimized-main" in element(tree, "settings-prefs").get("text", ""), "Settings card should show native prefs state")
        check(tree.has_key("dialog.settings.refresh") and tree.has_key("dialog.settings.open_prism"), "Settings should offer Refresh catalog and Open Prism")
    else:
        raise AssertionError(f"no verifier for {name}")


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
        summary = element(tree, "catalog-summary").get("text", "")
        check("Prism catalog ready" in summary, "live catalog should be ready")
        check("4 base packs" in summary, "live catalog should list four base packs")
        check("2 generated hidden" in summary, "generated/legacy player clones should be hidden")
        check("1 invalid skipped" in summary and "1 issue" in summary, "invalid instance should be reported")
        check(element(tree, "pack-title").get("text") == "Fabulously Optimized", "first sorted base pack should be selected")
        check(element(tree, "pack-subtitle").get("text") == "Minecraft 26.1 · Fabric 0.17.3", "live metadata should come from mmc-pack.json")
        check(tree.has_key("catalog-indicator") and not tree.has_key("fixture-indicator"), "live catalog indicator should show")
        check("fixture simulation only" in element(tree, "play").get("label", ""), "Play must stay fixture-only in M2")
        check(not tree.has_key("session-running"), "M2 must not start a game")
        check(prefs_path.exists(), "native preferences should be created in the managed root")
        check((prefs_path.stat().st_mode & 0o777) == 0o600, "native preferences file should be mode 0600")
        prefs = json.loads(prefs_path.read_text())
        check(prefs.get("schema_version") == 1, "native prefs schema should be 1")
        check(prefs.get("last_base_id") == "fabulously-optimized-copy", "first selected live pack should be persisted")
        check(not (root / "decksplit-native.json").is_symlink(), "prefs should be a regular file")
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
        check(str(root) in element(tree, "dialog.pack_picker.catalog_root").get("text", ""), "picker should show live root")
        check(tree.has_key("dialog.pack_picker.refresh"), "live picker should offer Refresh")
    elif case == "live_prefs_switch":
        check(element(tree, "pack-title").get("text") == "Fabulously Optimized", "main pack should be selected at end")
        check(element(tree, "pack-subtitle").get("text") == "Minecraft 26.4.1 · Fabric 0.18.0", "main pack metadata should be active")
        check(element(tree, "layout-resolved").get("text") == "Left / right", "per-pack layout should restore for main")
        check(element(tree, "connection-title").get("text") == "192.168.1.50:25565", "per-pack server should restore for main")
        check(tree.has_key("catalog-prefs") and "fabulously-optimized-main" in element(tree, "catalog-prefs").get("text", ""), "status row should show restored last pack")
        check(tree.dialog_keys() == [], "switching should leave no modal open")
        prefs = json.loads(prefs_path.read_text())
        check(prefs.get("last_base_id") == "fabulously-optimized-main", "global last pack should persist")
        main = prefs.get("pack_preferences", {}).get("fabulously-optimized-main", {})
        check(main.get("layout") == "left_right", "main layout should persist")
        check(main.get("server") == "192.168.1.50:25565", "main server should persist")
        tekkit = prefs.get("pack_preferences", {}).get("tekkit-main", {})
        check(tekkit.get("layout") == "automatic" and tekkit.get("server") is None, "tekkit should keep independent defaults")
    elif case == "live_refresh":
        check(tree.dialog_keys() == ["pack-dialog"], "refresh script should end in the pack picker")
        check(tree.has_key("dialog.pack_picker.pick:new-base-pack"), "refresh after editing Prism should discover new base pack")
        summary = element(tree, "dialog.pack_picker.catalog_summary").get("text", "")
        check("5 base packs" in summary, "refresh should report five base packs")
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
        prefs_text = element(tree, "catalog-prefs").get("text", "")
        check("existing file protected" in prefs_text, "status row should report protected invalid prefs")
        check("unavailable" not in element(tree, "play").get("label", ""), "prefs error must not block catalog use")
    elif case == "live_missing_root":
        check(not root.exists(), "missing root must not be created by scan or prefs save")
        check(tree.dialog_keys() == ["issues-dialog"], "missing root details should open")
        check(tree.has_text_containing(f"Prism root not found at {root}"), "missing root blocker should name the root")
        check(tree.label_contains("play", "unavailable") and element(tree, "play").get("disabled") is True, "Play should be disabled for missing root")
        check(str(root) in element(tree, "issues-catalog-root").get("text", ""), "issues should include missing root path")
    else:
        raise AssertionError(f"no live verifier for {case}")


def run_live_cases(binary: Path, out_dir: Path):
    manifest = []
    failures = []
    cases = [
        ("live_ready", "m2_live_ready", "1280x800", "copy"),
        ("live_picker", "m2_live_picker", "1280x800", "copy"),
        ("live_picker", "m2_live_picker", "800x600", "copy"),
        ("live_prefs_switch", "m2_live_prefs_switch", "1280x800", "copy"),
        ("live_refresh", "m2_live_refresh", "1280x800", "copy"),
        ("live_open_prism", "m2_live_open_prism", "1280x800", "copy"),
        ("live_open_prism_failure", "m2_live_open_prism_failure", "1280x800", "no_exe"),
        ("live_invalid_prefs", "m2_live_invalid_prefs", "1280x800", "invalid_prefs"),
        ("live_missing_root", "m2_live_missing_root", "1280x800", "missing_root"),
    ]
    with tempfile.TemporaryDirectory(prefix="decksplit-m2-live-") as temp:
        base = Path(temp)
        for case, script_name, size, mode in cases:
            stem = f"{case}-{size}"
            root = base / stem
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
            if mode == "no_exe":
                (root / "PrismLauncher/PrismLauncher").unlink()
                exe_before = None
            if mode == "invalid_prefs":
                invalid_before = b'{"schema_version": 2}\n'
                (root / "decksplit-native.json").write_bytes(invalid_before)

            script = SCRIPTS / f"{script_name}.json"
            cmd = [
                str(binary),
                "--root",
                str(root),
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


CASES = [
    ("pack_select", "default", "1280x800"),
    ("pack_select", "default", "800x600"),
    ("pack_select_duplicate_id", "default", "1280x800"),
    ("pack_picker_duplicate", "default", "1280x800"),
    ("layout_left_right", "default", "1280x800"),
    ("layout_focus_only", "default", "1280x800"),
    ("compact_focus_layout", "default", "800x600"),
    ("server_invalid", "default", "1280x800"),
    ("server_invalid", "default", "800x600"),
    ("server_cancel", "default", "1280x800"),
    ("server_valid", "default", "1280x800"),
    ("server_valid_apply", "default", "1280x800"),
    ("server_lan_apply", "default", "1280x800"),
    ("assignment_cancel", "default", "1280x800"),
    ("assignment_confirm", "default", "1280x800"),
    ("assignment_conflict_confirm", "default", "1280x800"),
    ("assignment_conflict_move", "default", "1280x800"),
    ("ambiguous_capture", "ambiguous", "1280x800"),
    ("ambiguous_session_only", "ambiguous", "1280x800"),
    ("swap_confirm", "default", "1280x800"),
    ("swap_escape_back", "default", "1280x800"),
    ("join_add_assign", "default", "1280x800"),
    ("join_cap", "default", "1280x800"),
    ("settings_reset", "default", "1280x800"),
    ("settings_reconnect", "disconnected", "1280x800"),
    ("menu_logs", "default", "1280x800"),
    ("logs_clear", "default", "1280x800"),
    ("about_modal", "default", "1280x800"),
    ("open_prism", "default", "1280x800"),
    ("escape_closes_modal", "default", "1280x800"),
    ("escape_restores_region_opener", "default", "1280x800"),
    ("escape_assign_subview", "default", "1280x800"),
    ("details_from_region", "default", "1280x800"),
    ("details_keyboard_focus", "default", "1280x800"),
    ("details_scroll_unassign", "player-details", "800x600"),
    ("player_unassign", "default", "1280x800"),
    ("directional_focus", "default", "1280x800"),
    ("modal_focus_trap", "default", "1280x800"),
    ("issues_duplicate", "default", "1280x800"),
    ("issues_warning", "warning", "1280x800"),
    ("no_packs_blocked", "no-packs", "1280x800"),
    ("play_running", "default", "1280x800"),
    ("play_running", "default", "1280x720"),
    ("play_running", "default", "800x600"),
    ("play_stop", "default", "1280x800"),
    ("play_failure", "default", "1280x800"),
    ("play_failure", "default", "800x600"),
    ("retry_failure", "launch-failure", "1280x800"),
    ("escape_stops_session", "default", "1280x800"),
    ("dismiss_failure", "launch-failure", "1280x800"),
    ("catalog_open_prism_preview", "catalog-ready", "1280x800", "catalog_open_prism"),
    ("catalog_picker_status", "catalog-pack-picker", "1280x800", "catalog_snapshot"),
    ("catalog_picker_status", "catalog-pack-picker", "800x600", "catalog_snapshot"),
    ("catalog_missing_root_blocked", "catalog-missing-root", "1280x800", "no_packs_blocked"),
    ("catalog_missing_root_blocked", "catalog-missing-root", "800x600", "no_packs_blocked"),
    ("catalog_invalid_blocked", "catalog-invalid", "1280x800", "no_packs_blocked"),
    ("catalog_loading_blocked", "catalog-loading", "1280x800", "no_packs_blocked"),
    ("catalog_stale_details", "catalog-stale", "1280x800", "issues_warning"),
    ("catalog_stale_details", "catalog-stale", "800x600", "issues_warning"),
    ("catalog_prefs_error_details", "catalog-prefs-error", "1280x800", "issues_warning"),
    ("catalog_settings_live", "catalog-ready", "1280x800", "catalog_settings_open"),
    ("catalog_settings_live", "catalog-ready", "800x600", "catalog_settings_open"),
]


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--bin", default=str(ROOT / "target/debug/decksplit-app"))
    parser.add_argument("--out", default=str(ROOT / "artifacts/m2/final/scripts"))
    args = parser.parse_args()

    binary = Path(args.bin)
    if not binary.exists():
        print(f"missing binary: {binary} (run `cargo build -p decksplit-app`)", file=sys.stderr)
        return 2
    out_dir = Path(args.out)
    if not out_dir.is_absolute():
        out_dir = ROOT / out_dir
    out_dir.mkdir(parents=True, exist_ok=True)
    fixture_before = dir_digest(FIXTURE_ROOT)

    failures = []
    manifest = []
    for case in CASES:
        if len(case) == 4:
            name, scene, size, script_name = case
        else:
            name, scene, size = case
            script_name = name
        script = SCRIPTS / f"{script_name}.json"
        stem = f"{name}-{size}"
        png = out_dir / f"{stem}.png"
        tree_path = out_dir / f"{stem}.json"
        command = [
            str(binary),
            "--scene",
            scene,
            "--script",
            str(script),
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
        ]
        result = subprocess.run(command, cwd=ROOT, text=True, capture_output=True)
        if result.returncode != 0:
            failures.append((stem, f"exit {result.returncode}: {result.stderr.strip()[-400:]}"))
            print(f"FAIL {stem}: exit {result.returncode}")
            continue
        try:
            tree = Tree(tree_path)
            expected = [float(v) for v in size.split("x")]
            check(tree.viewport == expected, f"viewport {tree.viewport} != {expected}")
            check(tree.scale == 1.0, f"expected exact-pixel scale 1, got {tree.scale}")
            verify(name, tree)
        except AssertionError as error:
            failures.append((stem, str(error)))
            print(f"FAIL {stem}: {error}")
            continue
        manifest.append({"case": name, "scene": scene, "size": size, "png": str(png.relative_to(ROOT)), "tree": str(tree_path.relative_to(ROOT))})
        print(f"PASS {stem}")

    live_manifest, live_failures = run_live_cases(binary, out_dir)
    manifest.extend(live_manifest)
    failures.extend(live_failures)
    total = len(CASES) + len(live_manifest) + len(live_failures)
    (out_dir / "manifest.json").write_text(json.dumps({"checks": manifest}, indent=2) + "\n")
    fixture_after = dir_digest(FIXTURE_ROOT)
    if fixture_after != fixture_before:
        failures.append(("fixture-root", "repository fixtures/prism-root was modified by headless checks"))
        print("FAIL fixture-root: repository fixtures/prism-root was modified", file=sys.stderr)
    print(f"\n{len(manifest)}/{total} scripted headless checks passed")
    if failures:
        for stem, message in failures:
            print(f"  FAILED {stem}: {message}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
