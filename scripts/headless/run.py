#!/usr/bin/env python3
"""Run DeckSplit's scripted headless interaction checks.

Each scenario drives the real native Rune app through `--script` (the pinned Rune
headless input format), writes a PNG and element tree at the script's `end` mark,
and asserts the resulting fixture state through the rendered tree.

Usage:
    python3 scripts/headless/run.py [--bin target/debug/decksplit-app] [--out artifacts/m1/scripts]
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


def assert_true(condition: bool, message: str) -> None:
    if not condition:
        raise AssertionError(message)


def element(tree: Tree, key: str):
    found = tree.element(key)
    assert_true(found is not None, f"missing element key {key!r}")
    return found


def check(condition: bool, message: str) -> None:
    assert_true(condition, message)


def verify(name: str, tree: Tree) -> None:
    if name == "pack_select":
        trigger = element(tree, "pack-trigger")
        check("currently Tekkit" in trigger.get("label", ""), "pack trigger should show Tekkit")
        check(tree.has_text("Stable ID: tekkit-main"), "stable pack ID should be shown")
        check(tree.has_text_containing("Controlify not detected"), "nonblocking Controlify warning missing")
        check(not tree.has_key("pack-dialog"), "pack picker should close after selection")
        check(tree.has_text("No blockers"), "Controlify warning must not block Play")
    elif name == "pack_select_duplicate_id":
        trigger = element(tree, "pack-trigger")
        check("currently Fabulously Optimized" in trigger.get("label", ""), "duplicate display name expected")
        check(tree.has_text("Stable ID: fabulously-optimized-copy"), "selection must use stable ID")
        check(tree.has_text("Minecraft 26.1 · Fabric"), "selected copy metadata should update")
        check(
            tree.has_text_containing("using stable ID fabulously-optimized-copy"),
            "duplicate display-name warning should name stable ID",
        )
    elif name == "layout_left_right":
        check(tree.has_text("2 active slot(s) · Left / right"), "layout summary should show Left / right")
        check(tree.has_text("640×800 each on 1280×800"), "layout geometry should be left/right 640x800")
        check(tree.focused_key() == "layout-left-right", "keyboard Enter should keep focus on layout")
    elif name == "compact_focus_layout":
        check(tree.viewport == [800.0, 600.0], "compact viewport should be 800x600 logical")
        check(tree.has_text("2 active slot(s) · Left / right"), "layout summary should show Left / right")
        check(tree.focused_key() == "layout-left-right", "focus should stay on layout-left-right")
        rect = element(tree, "layout-left-right")["rect"]
        viewport = element(tree, "lobby-scroll")["rect"]
        check(viewport[1] <= rect[1], "focused compact control should scroll above the footer")
        check(rect[1] + rect[3] <= viewport[1] + viewport[3], "focused compact control should scroll inside the viewport")
    elif name == "server_invalid":
        server = element(tree, "server-input")
        check(server.get("text") == "bad host", "typed server text should be present")
        helper = element(tree, "server-helper")
        check(helper.get("role") == "alert", "invalid server helper should be an alert")
        check("must not contain spaces" in helper.get("text", ""), "invalid server reason missing")
        check(tree.has_text("1 blocker(s) must be resolved before Play can simulate"), "Play should be blocked")
    elif name == "server_valid":
        server = element(tree, "server-input")
        check(server.get("text") == "192.168.1.50:25565", "valid server endpoint should be present")
        helper = element(tree, "server-helper")
        check(helper.get("role") == "status", "valid server helper should be status")
        check("Optional endpoint passed" in helper.get("text", ""), "valid helper text missing")
        check(tree.has_text("Ready to simulate · 2 active slot(s) · no launch occurs"), "Play should be ready")
    elif name == "assignment_cancel":
        check(tree.has_key("logs-dialog"), "logs dialog should be open")
        check(tree.has_text("Controller assignment cancelled"), "cancel should be logged")
        check(tree.has_key("unassigned:evdev-8bitdo"), "8BitDo must remain unassigned after cancel")
        check(not tree.has_key("assignment-dialog"), "assignment dialog should close")
    elif name == "assignment_confirm":
        check(tree.has_key("logs-dialog"), "logs dialog should be open")
        check(tree.has_text("Assigned 8BitDo Ultimate to Alina (remembered)"), "confirm should log assignment")
        check(tree.has_key("unassigned:evdev-xbox"), "Alina's previous controller should become unassigned")
        check(not tree.has_key("assignment-dialog"), "assignment dialog should close")
    elif name == "assignment_conflict_confirm":
        check(tree.has_key("assignment-dialog"), "conflict must keep assignment dialog open")
        error = element(tree, "assignment-error")
        check("already assigned to Alina" in error.get("text", ""), "conflict error should name current owner")
        check(tree.has_key("assignment-move"), "explicit move action should be offered")
        check(tree.has_key("capture-result"), "captured controller summary should be visible")
    elif name == "assignment_conflict_move":
        check(tree.has_text("Assigned Xbox Wireless Controller to Kalle (remembered)"), "move should be logged")
        check(tree.has_key("unassigned:evdev-deck"), "Kalle's old controller should become unassigned")
        check(tree.has_key("unassigned:evdev-8bitdo"), "unrelated controller should stay unassigned")
        check(not tree.has_key("assignment-dialog"), "assignment dialog should close after move")
    elif name == "ambiguous_capture":
        check(tree.has_key("assignment-dialog"), "assignment dialog should stay open")
        check(tree.has_key("capture-result"), "capture result should be visible")
        check(tree.has_text_containing("assigned for this session only"), "session-only scope must be explained")
        check(tree.has_text_containing("No reliable serial — ambiguous"), "ambiguous identity must stay visible")
    elif name == "ambiguous_session_only":
        check(tree.has_text("Session only"), "player row should show session-only status")
        check(tree.has_text("Assigned Xbox Wireless Controller to Kalle (this session only)"), "log should say session only")
        check(tree.has_key("unassigned:event-2"), "other identical controller must stay unassigned")
        check(not tree.has_key("assignment-dialog"), "assignment dialog should close")
    elif name == "no_packs_blocked":
        check(tree.has_key("logs-dialog"), "logs dialog should be open")
        check(tree.has_text_containing("Play blocked by 1 validation blocker(s)"), "Play must be blocked and logged")
        check(tree.has_text("No base Minecraft instance found"), "empty catalog blocker missing")
        check(not tree.has_key("session-running"), "no session may start without packs")
        check(not tree.has_key("session-failed"), "blocked Play must stay in lobby")
    elif name == "play_running":
        check(tree.has_key("session-running"), "simulated running screen missing")
        check(tree.has_text("SIMULATED SESSION — NO GAME LAUNCHED"), "simulation banner missing")
        check(tree.has_text("Running fixture session"), "running heading missing")
        check(tree.has_text_containing("2 simulated slot(s)"), "slot summary missing")
        check(tree.has_key("stop-session"), "stop action missing")
        check(not tree.has_key("session-failed"), "running screen must not be failed")
    elif name == "play_stop":
        check(tree.has_key("logs-dialog"), "logs dialog should be open")
        check(
            tree.has_text_containing("Play requested — FIXTURE SIMULATION started for 2 slot(s)"),
            "Play simulation should be logged",
        )
        check(tree.has_text("Left simulated session — returned to lobby"), "stop should be logged")
        check(not tree.has_key("session-running"), "stop should return to lobby")
    elif name == "play_failure":
        check(tree.has_key("session-failed"), "simulated failure screen missing")
        check(tree.has_text("SIMULATED FAILURE — NO GAME LAUNCHED"), "failure simulation banner missing")
        check(
            tree.has_text_containing("simulated, no process launched"),
            "failure must state it is simulated",
        )
        check(tree.has_key("retry-session") and tree.has_key("dismiss-failure"), "failure actions missing")
        check(not tree.has_key("session-running"), "failure must not show running")
    elif name == "retry_failure":
        check(tree.has_key("session-running"), "retry should reach simulated running")
        check(tree.has_text("SIMULATED SESSION — NO GAME LAUNCHED"), "simulation banner missing after retry")
        check(not tree.has_key("session-failed"), "failure screen should be gone after retry")
    elif name == "escape_closes_modal":
        check(not tree.has_key("pack-dialog"), "Escape must close the pack picker")
        check(tree.dialog_keys() == [], "no dialog should remain open")
        check(tree.has_key("pack-trigger"), "lobby should be restored")
    elif name == "escape_stops_session":
        check(tree.has_key("logs-dialog"), "logs dialog should be open")
        check(tree.has_text("Left simulated session — returned to lobby"), "Escape must stop simulated session")
        check(tree.has_text_containing("Play requested — FIXTURE SIMULATION started"), "Play should have started first")
        check(not tree.has_key("session-running"), "lobby should be restored after Escape")
    elif name == "focus_tab_enter":
        check(tree.has_key("logs-dialog"), "Tab, Tab, Enter should open the Logs dialog")
        check(tree.dialog_keys() == ["logs-dialog"], "only the logs dialog should be open")
    elif name == "focus_shift_tab":
        check(tree.focused_key() == "open-logs", "Shift+Tab from About should focus Logs")
        check(tree.dialog_keys() == [], "no dialog should be opened")
    elif name == "settings_reset":
        check(tree.dialog_keys() == [], "reset fixture should close settings and restore lobby")
        trigger = element(tree, "pack-trigger")
        check("currently Fabulously Optimized" in trigger.get("label", ""), "default pack should be restored")
        check(not tree.has_text("Simulate launch failure on next Play"), "settings dialog should be closed")
        check(tree.has_text("Ready to simulate · 2 active slot(s) · no launch occurs"), "default readiness missing")
    else:
        raise AssertionError(f"no verifier for {name}")


CASES = [
    ("pack_select", "default", "1280x800"),
    ("pack_select", "default", "800x600"),
    ("pack_select_duplicate_id", "default", "1280x800"),
    ("layout_left_right", "default", "1280x800"),
    ("compact_focus_layout", "default", "800x600"),
    ("server_invalid", "default", "1280x800"),
    ("server_valid", "default", "1280x800"),
    ("assignment_cancel", "default", "1280x800"),
    ("assignment_confirm", "default", "1280x800"),
    ("assignment_conflict_confirm", "default", "1280x800"),
    ("assignment_conflict_move", "default", "1280x800"),
    ("ambiguous_capture", "ambiguous", "1280x800"),
    ("ambiguous_session_only", "ambiguous", "1280x800"),
    ("no_packs_blocked", "no-packs", "1280x800"),
    ("play_running", "default", "1280x800"),
    ("play_running", "default", "1280x720"),
    ("play_running", "default", "800x600"),
    ("play_stop", "default", "1280x800"),
    ("play_failure", "default", "1280x800"),
    ("retry_failure", "launch-failure", "1280x800"),
    ("escape_closes_modal", "default", "1280x800"),
    ("escape_stops_session", "default", "1280x800"),
    ("focus_tab_enter", "default", "1280x800"),
    ("focus_shift_tab", "default", "1280x800"),
    ("settings_reset", "default", "1280x800"),
]


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--bin", default=str(ROOT / "target/debug/decksplit-app"))
    parser.add_argument("--out", default=str(ROOT / "artifacts/m1/scripts"))
    args = parser.parse_args()

    binary = Path(args.bin)
    if not binary.exists():
        print(f"missing binary: {binary} (run `cargo build -p decksplit-app`)", file=sys.stderr)
        return 2
    out_dir = Path(args.out)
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
