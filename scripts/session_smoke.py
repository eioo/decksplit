#!/usr/bin/env python3
"""Reproducible local M5 session coordinator smoke checks (no real Prism/Minecraft).

Uses a temporary synthetic root, a bridge wrapper that only patches the host desktop-Prism
guard, a fake Prism executable that launches a short-lived process named `java`, and synthetic
evdev files bound to ephemeral `/dev/input/event41/42` nodes. Exercises two explicit player
aliases in isolated direct-bwrap slots, Controlify warning propagation, structured events,
device isolation, plus clean cancellation. Repository fixtures are untouched.

Evidence goes to `artifacts/m5/final/session*` (gitignored).
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def write_exec(path: Path, text: str) -> None:
    path.write_text(text)
    path.chmod(0o755)


def build_fixture(scratch: Path, name: str, java_sleep: str) -> tuple[Path, Path, Path, Path, Path]:
    root = scratch / f"{name}-root"
    prism = root / "PrismLauncher"
    (prism / "instances/foo/minecraft/mods").mkdir(parents=True)
    (prism / "libraries").mkdir()
    (prism / "accounts.json").write_text(
        json.dumps(
            {
                "formatVersion": 3,
                "accounts": [
                    {
                        "profile": {"name": "Owner", "id": "a" * 32},
                        "type": "MSA",
                        "entitlement": {"ownsMinecraft": True},
                        "active": True,
                        "accessToken": "SECRET-TOKEN-MUST-NOT-APPEAR",
                    }
                ],
            }
        )
    )
    (prism / "instances/foo/instance.cfg").write_text("[General]\nname=Fabulously Optimized\n")
    (prism / "instances/foo/mmc-pack.json").write_text(
        json.dumps({"components": [{"uid": "net.minecraft", "version": "1.21"}]})
    )
    java_bin = scratch / "java-bin" / "java"
    java_bin.parent.mkdir(exist_ok=True)
    shutil.copyfile("/bin/sleep", java_bin)
    java_bin.chmod(0o755)
    prism_script = f"""#!/bin/sh
original="$*"
offline=; launch=
while [ $# -gt 0 ]; do
  case "$1" in
    --offline) offline="$2"; shift 2;;
    --launch) launch="$2"; shift 2;;
    --dir|--profile|--server) shift 2;;
    *) shift;;
  esac
done
printf '%s\\n' "$original" > "{root}/invocation-$offline.txt"
ls /dev/input > "{root}/devices-$offline.txt"
base="$(cd "$(dirname "$0")/.." && pwd)"
dest="$base/PrismLauncher/instances/$launch"
( cd "$dest" && exec "{java_bin}" {java_sleep} >/dev/null 2>&1 ) &
echo "fake-prism-$offline"
exit 0
"""
    write_exec(prism / "PrismLauncher", prism_script)
    backend = ROOT / "backend"
    wrapper = scratch / f"{name}-bridge-wrapper.py"
    wrapper.write_text(
        "#!/usr/bin/env python3\n"
        "import sys\n"
        f"sys.path.insert(0, {str(backend)!r})\n"
        "import bridge, decksplit4 as v\n"
        "v.desktop_prism_closed = lambda root: None\n"
        "raise SystemExit(bridge.main(sys.argv[1:]))\n"
    )
    wrapper.chmod(0o755)
    device_a = scratch / f"{name}-event-a.bin"
    device_b = scratch / f"{name}-event-b.bin"
    device_hidden = scratch / f"{name}-event-hidden.bin"
    for path in (device_a, device_b, device_hidden):
        path.write_bytes(b"\0" * 24)
    return root, wrapper, device_a, device_b, device_hidden


def run_cli(cli: Path, args: list[str]) -> subprocess.CompletedProcess:
    return subprocess.run(
        [str(cli), *args],
        cwd=ROOT,
        text=True,
        capture_output=True,
        timeout=30,
    )


def verify_two_slots(out: Path, root: Path) -> dict:
    manifest = json.loads((out / "manifest.json").read_text())
    assert manifest["schema_version"] == 1, manifest
    assert manifest["backend"] == "direct-bwrap-test", manifest
    assert manifest["cancelled"] is False and manifest["timed_out"] is False, manifest
    assert [slot["succeeded"] for slot in manifest["slots"]] == [True, True], manifest
    events = manifest["events"]
    for index, alias in enumerate(("Kalle", "Alina")):
        slot_events = [item for item in events if item["slot_index"] == index]
        names = [item["event"] for item in slot_events]
        assert names == ["prepared", "starting", "child_started", "exited"], (alias, names)
        prepared = slot_events[0]["payload"]
        assert prepared["player_alias"] == alias, prepared
        assert prepared["controlify_detected"] is False, prepared
        assert any("Controlify not detected" in warning for warning in prepared["warnings"]), prepared
        exited = slot_events[-1]["payload"]
        assert exited["exit_code"] == 0, exited
    for alias, assigned, other in (("Kalle", "event41", "event42"), ("Alina", "event42", "event41")):
        args_text = (root / f"invocation-{alias}.txt").read_text()
        devices = (root / f"devices-{alias}.txt").read_text().splitlines()
        assert f"--offline {alias}" in args_text, args_text
        assert "--profile Owner" in args_text, args_text
        assert "--server 192.168.1.50:25565" in args_text, args_text
        assert assigned in devices, devices
        assert other not in devices, devices
        assert "event43" not in devices, devices
        log = (out / "logs" / f"slot-{0 if alias == 'Kalle' else 1}.log").read_text()
        assert "SECRET-TOKEN-MUST-NOT-APPEAR" not in log
    state = json.loads((root / "decksplit-v4.json").read_text())
    assert state["schema"] == 4
    players = state["packs"]["foo"]["players"]
    assert set(players) == {"Kalle", "Alina"}, players
    assert players["Kalle"]["id"] != players["Alina"]["id"], players
    assert not (root / "v4-handlers").exists()
    assert not (root / "PartyDeck").exists()
    assert "SECRET-TOKEN-MUST-NOT-APPEAR" not in (out / "manifest.json").read_text()
    return {
        "manifest": str(out / "manifest.json"),
        "events": [f"{item['slot_index']}:{item['event']}" for item in events],
        "warnings": manifest["events"][0]["payload"]["warnings"],
    }


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--bin-dir", default=str(ROOT / "target/debug"))
    parser.add_argument("--out-root", default=str(ROOT / "artifacts/m5/final"))
    args = parser.parse_args()
    cli = Path(args.bin_dir) / "decksplit-session-cli"
    if not cli.is_file():
        print(f"missing {cli}; run `cargo build -p decksplit-runtime --locked`", file=sys.stderr)
        return 2
    if shutil.which("bwrap") is None:
        print("bwrap is missing; session coordinator smoke cannot run", file=sys.stderr)
        return 2
    out_root = Path(args.out_root)
    out_root.mkdir(parents=True, exist_ok=True)
    scratch = ROOT / "target/tmp" / f"session-smoke-{os.getpid()}"
    if scratch.exists():
        shutil.rmtree(scratch)
    scratch.mkdir(parents=True)
    try:
        root, wrapper, device_a, device_b, device_hidden = build_fixture(scratch, "two", "0.35")
        out = out_root / "session-two-slots"
        if out.exists():
            shutil.rmtree(out)
        result = run_cli(
            cli,
            [
                "--root", str(root),
                "--bridge", str(wrapper),
                "--base-id", "foo",
                "--player", f"Kalle={device_a}:/dev/input/event41",
                "--player", f"Alina={device_b}:/dev/input/event42",
                "--server", "192.168.1.50:25565",
                "--display", "direct",
                "--screen", "1280x800",
                "--layout", "top-bottom",
                "--wait-ms", "10000",
                "--spawn-delay-ms", "20",
                "--out", str(out),
            ],
        )
        if result.returncode != 0:
            print(result.stdout)
            print(result.stderr, file=sys.stderr)
            print(f"session smoke CLI failed with {result.returncode}", file=sys.stderr)
            return 1
        evidence = verify_two_slots(out, root)
        (out_root / "session-two-slots.json").write_text(json.dumps(evidence, indent=2) + "\n")
        print("PASS two-slot explicit-alias session (isolated devices, events, warnings)")

        root_cancel, wrapper_cancel, device_cancel, _, _ = build_fixture(scratch, "cancel", "30")
        cancel_out = out_root / "session-cancel"
        if cancel_out.exists():
            shutil.rmtree(cancel_out)
        result = run_cli(
            cli,
            [
                "--root", str(root_cancel),
                "--bridge", str(wrapper_cancel),
                "--base-id", "foo",
                "--player", f"Kalle={device_cancel}:/dev/input/event41",
                "--display", "direct",
                "--cancel-after-ms", "120",
                "--grace-ms", "500",
                "--kill-ms", "400",
                "--spawn-delay-ms", "20",
                "--out", str(cancel_out),
            ],
        )
        if result.returncode != 0:
            print(result.stdout)
            print(result.stderr, file=sys.stderr)
            print(f"session cancel CLI failed with {result.returncode}", file=sys.stderr)
            return 1
        cancel_manifest = json.loads((cancel_out / "manifest.json").read_text())
        assert cancel_manifest["cancelled"] is True, cancel_manifest
        assert all(slot["stopped_by_request"] for slot in cancel_manifest["slots"]), cancel_manifest
        assert all(slot["error"] is None for slot in cancel_manifest["slots"]), cancel_manifest
        (out_root / "session-cancel.json").write_text(
            json.dumps({"cancelled": True, "slots": cancel_manifest["slots"]}, indent=2) + "\n"
        )
        print("PASS session cancellation (owned group stopped cleanly)")
        return 0
    finally:
        shutil.rmtree(scratch, ignore_errors=True)


if __name__ == "__main__":
    raise SystemExit(main())
