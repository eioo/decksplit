#!/usr/bin/env python3
"""Reproducible local M4 runtime isolation smoke checks (no Minecraft/Java/gamescope).

Runs the extracted `decksplit-runtime-cli` with harmless `decksplit-slot-probe` programs inside
Bubblewrap in explicit direct-bwrap test mode (no nested display). Synthetic evdev files under
`target/tmp` are bound to ephemeral `/dev/input/eventN` nodes; repository fixtures are untouched.

Evidence outputs go to `artifacts/m4/final/runtime*` (gitignored).
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import struct
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
EV_KEY = 1
BTN_SOUTH = 0x130
BTN_EAST = 0x131


def input_event_button(code: int, value: int) -> bytes:
    # struct input_event on x86_64: timeval (16 bytes) + u16 type + u16 code + i32 value.
    return b"\0" * 16 + struct.pack("=HHi", EV_KEY, code, value)


def write_device(path: Path, code: int) -> None:
    path.write_bytes(input_event_button(code, 1))


def run_cli(binary: Path, args: list[str], env: dict[str, str] | None = None):
    return subprocess.run(
        [str(binary), *args],
        cwd=ROOT,
        env=env,
        text=True,
        capture_output=True,
        timeout=30,
    )


def nodes_by_path(report: dict) -> dict[str, dict]:
    return {node["path"]: node for node in report["input"]}


def verify_reports(out: Path) -> dict:
    manifest = json.loads((out / "manifest.json").read_text())
    assert manifest["schema_version"] == 1, manifest
    assert manifest["backend"] == "direct-bwrap-test", manifest
    assert manifest["cancelled"] is False and manifest["timed_out"] is False, manifest
    assert [slot["succeeded"] for slot in manifest["slots"]] == [True, True], manifest
    report_a = json.loads((out / "slot-0-report.json").read_text())
    report_b = json.loads((out / "slot-1-report.json").read_text())
    assert report_a["slot_index"] == 0 and report_b["slot_index"] == 1
    assert report_a["panel"] == {
        "width": 1280,
        "height": 400,
        "x": 0,
        "y": 0,
        "source": "args",
    }, report_a["panel"]
    assert report_b["panel"] == {
        "width": 1280,
        "height": 400,
        "x": 0,
        "y": 400,
        "source": "args",
    }, report_b["panel"]
    for report in (report_a, report_b):
        display = report["display"]
        assert display["width"] > 0 and display["height"] > 0, display
        assert display["source"] in ("xdpyinfo", "panel-fallback"), display
    nodes_a = nodes_by_path(report_a)
    nodes_b = nodes_by_path(report_b)
    assert nodes_a["/dev/input/event41"]["signals"] == ["button:South:pressed"], nodes_a
    assert nodes_b["/dev/input/event42"]["signals"] == ["button:East:pressed"], nodes_b
    for nodes, assigned, other in (
        (nodes_a, "event41", "event42"),
        (nodes_b, "event42", "event41"),
    ):
        assert f"/dev/input/{assigned}" in nodes
        assert f"/dev/input/{other}" not in nodes
        assert "/dev/input/event43" not in nodes
        masked = nodes["/dev/input/hidraw9"]
        assert masked["readable"] is False and masked["error"], masked
    return {
        "reports": [str(out / "slot-0-report.json"), str(out / "slot-1-report.json")],
        "display_a": report_a["display"],
        "display_b": report_b["display"],
        "signals_a": nodes_a["/dev/input/event41"]["signals"],
        "signals_b": nodes_b["/dev/input/event42"]["signals"],
    }


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--bin-dir", default=str(ROOT / "target/debug"))
    parser.add_argument("--out-root", default=str(ROOT / "artifacts/m4/final"))
    args = parser.parse_args()

    bin_dir = Path(args.bin_dir)
    cli = bin_dir / "decksplit-runtime-cli"
    probe = bin_dir / "decksplit-slot-probe"
    for binary in (cli, probe):
        if not binary.is_file():
            print(f"missing {binary}; run `cargo build -p decksplit-runtime --locked`", file=sys.stderr)
            return 2
    if shutil.which("bwrap") is None:
        print("bwrap is missing; direct-bwrap isolation check cannot run", file=sys.stderr)
        return 2

    out_root = Path(args.out_root)
    out_root.mkdir(parents=True, exist_ok=True)
    scratch = ROOT / "target/tmp" / f"runtime-smoke-{os.getpid()}"
    if scratch.exists():
        shutil.rmtree(scratch)
    scratch.mkdir(parents=True)
    try:
        event_a = scratch / "event-a.bin"
        event_b = scratch / "event-b.bin"
        write_device(event_a, BTN_SOUTH)
        write_device(event_b, BTN_EAST)

        out = out_root / "runtime"
        if out.exists():
            shutil.rmtree(out)
        result = run_cli(
            cli,
            [
                "--display",
                "direct",
                "--screen",
                "1280x800",
                "--layout",
                "top-bottom",
                "--slots",
                "2",
                "--device",
                f"0:gamepad:{event_a}:/dev/input/event41",
                "--device",
                f"1:gamepad:{event_b}:/dev/input/event42",
                "--mask-hidraw",
                "/dev/input/hidraw9",
                "--duration-ms",
                "80",
                "--spawn-delay-ms",
                "10",
                "--out",
                str(out),
                "--wait-ms",
                "5000",
            ],
        )
        if result.returncode != 0:
            print(result.stdout)
            print(result.stderr, file=sys.stderr)
            print(f"runtime smoke CLI failed with {result.returncode}", file=sys.stderr)
            return 1
        evidence = verify_reports(out)
        (out_root / "runtime-isolation.json").write_text(
            json.dumps(evidence, indent=2) + "\n"
        )
        print("PASS runtime isolation (two direct-bwrap probe slots)")

        cancel_out = out_root / "runtime-cancel"
        if cancel_out.exists():
            shutil.rmtree(cancel_out)
        result = run_cli(
            cli,
            [
                "--display",
                "direct",
                "--duration-ms",
                "5000",
                "--cancel-after-ms",
                "100",
                "--grace-ms",
                "500",
                "--kill-ms",
                "400",
                "--out",
                str(cancel_out),
                "--wait-ms",
                "5000",
            ],
        )
        if result.returncode != 0:
            print(result.stdout)
            print(result.stderr, file=sys.stderr)
            return 1
        cancel_manifest = json.loads((cancel_out / "manifest.json").read_text())
        assert cancel_manifest["cancelled"] is True, cancel_manifest
        assert all(slot["stopped_by_request"] for slot in cancel_manifest["slots"])
        assert all(slot["error"] is None for slot in cancel_manifest["slots"])
        print("PASS cancellation graceful stop")

        forced_out = out_root / "runtime-forced"
        if forced_out.exists():
            shutil.rmtree(forced_out)
        child_pid_path = scratch / "forced-child.pid"
        script = f"trap '' TERM; sleep 60 & echo $! > {child_pid_path}; wait"
        result = run_cli(
            cli,
            [
                "--display",
                "direct",
                "--program",
                "/bin/sh",
                "--program-arg",
                "-c",
                "--program-arg",
                script,
                "--spawn-delay-ms",
                "10",
                "--wait-ms",
                "150",
                "--grace-ms",
                "150",
                "--kill-ms",
                "600",
                "--out",
                str(forced_out),
            ],
        )
        if result.returncode != 0:
            print(result.stdout)
            print(result.stderr, file=sys.stderr)
            return 1
        forced_manifest = json.loads((forced_out / "manifest.json").read_text())
        assert forced_manifest["timed_out"] is True, forced_manifest
        assert all(slot["forced"] is True for slot in forced_manifest["slots"]), forced_manifest
        child_pid = int(child_pid_path.read_text().strip())
        deadline = time.monotonic() + 2.0
        alive = True
        while time.monotonic() < deadline:
            try:
                os.kill(child_pid, 0)
            except ProcessLookupError:
                alive = False
                break
            time.sleep(0.02)
        assert not alive, f"stubborn descendant {child_pid} survived forced stop"
        print("PASS forced cleanup after grace timeout (stubborn descendant reaped)")
        print("DeckSplit M4 local runtime smoke checks passed (direct-bwrap; gamescope/KWin pending)")
        return 0
    finally:
        shutil.rmtree(scratch, ignore_errors=True)


if __name__ == "__main__":
    raise SystemExit(main())
