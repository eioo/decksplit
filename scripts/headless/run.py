#!/usr/bin/env python3
"""Run DeckSplit's scripted headless interaction checks.

Each scenario drives the real native Rune app through `--script` (the pinned Rune
headless input format), writes a PNG and element tree at the script's `end` mark,
and asserts the resulting fixture state through the rendered tree.

Usage:
    python3 scripts/headless/run.py [--bin target/debug/decksplit-app] [--out artifacts/m1.5/scripts]
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SCRIPTS = Path(__file__).resolve().parent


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
        check(tree.has_text_containing("No Prism executable or catalog is read"), "Prism safety note missing")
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
    else:
        raise AssertionError(f"no verifier for {name}")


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
]


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--bin", default=str(ROOT / "target/debug/decksplit-app"))
    parser.add_argument("--out", default=str(ROOT / "artifacts/m1.5/final/scripts"))
    args = parser.parse_args()

    binary = Path(args.bin)
    if not binary.exists():
        print(f"missing binary: {binary} (run `cargo build -p decksplit-app`)", file=sys.stderr)
        return 2
    out_dir = Path(args.out)
    if not out_dir.is_absolute():
        out_dir = ROOT / out_dir
    out_dir.mkdir(parents=True, exist_ok=True)

    failures = []
    manifest = []
    for name, scene, size in CASES:
        script = SCRIPTS / f"{name}.json"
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

    (out_dir / "manifest.json").write_text(json.dumps({"checks": manifest}, indent=2) + "\n")
    print(f"\n{len(manifest)}/{len(CASES)} scripted headless checks passed")
    if failures:
        for stem, message in failures:
            print(f"  FAILED {stem}: {message}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
