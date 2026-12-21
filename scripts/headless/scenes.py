#!/usr/bin/env python3
"""Render every committed DeckSplit scene at the M3 target sizes.

Writes PNG and element-tree outputs at exact logical pixels (`--scale 1`) plus a
manifest, and verifies PNG dimensions, tree viewport and tree scale.

Usage:
    python3 scripts/headless/scenes.py [--bin target/debug/decksplit-app] [--out artifacts/m3/final/scenes]
"""

from __future__ import annotations

import argparse
import json
import struct
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

SCENES = [
    "default",
    "left-right",
    "four-players",
    "three-players",
    "one-player",
    "no-players",
    "no-packs",
    "ambiguous",
    "disconnected",
    "warning",
    "long-names",
    "swapped",
    "player-details",
    "player-swap",
    "swap-confirm",
    "assignment",
    "assignment-conflict",
    "join",
    "connection",
    "issues",
    "open-prism",
    "menu",
    "running",
    "launch-failure",
    "pack-picker",
    "settings",
    "logs",
    "about",
    "catalog-ready",
    "catalog-loading",
    "catalog-missing-root",
    "catalog-missing-prism",
    "catalog-missing-instances",
    "catalog-installing",
    "catalog-install-failed",
    "catalog-stale",
    "catalog-invalid",
    "catalog-prefs-error",
    "catalog-pack-picker",
    "catalog-open-prism",
    "controller-conflict",
    "controller-port",
    "controllers-virtual",
    "live-preparing",
    "live-running",
    "live-failed",
]
SIZES = ["1280x800", "1280x720", "800x600"]
EXTRA_SIZES = [
    ("default", "1920x1080"),
    ("four-players", "1920x1080"),
    ("left-right", "1920x1080"),
]
RENDERS = [(scene, size) for scene in SCENES for size in SIZES] + EXTRA_SIZES


def png_size(path: Path) -> tuple[int, int]:
    header = path.read_bytes()[:24]
    if header[:8] != b"\x89PNG\r\n\x1a\n":
        raise AssertionError(f"{path} is not a PNG")
    return struct.unpack(">II", header[16:24])


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--bin", default=str(ROOT / "target/debug/decksplit-app"))
    parser.add_argument("--out", default=str(ROOT / "artifacts/m3/final/scenes"))
    args = parser.parse_args()

    binary = Path(args.bin)
    if not binary.exists():
        print(f"missing binary: {binary} (run `cargo build -p decksplit-app`)", file=sys.stderr)
        return 2
    out_dir = Path(args.out)
    if not out_dir.is_absolute():
        out_dir = ROOT / out_dir
    shots = out_dir / "screenshots"
    trees = out_dir / "trees"
    shots.mkdir(parents=True, exist_ok=True)
    trees.mkdir(parents=True, exist_ok=True)

    artifacts = []
    for scene, size in RENDERS:
        png = shots / f"{scene}-{size}.png"
        tree_path = trees / f"{scene}-{size}.json"
        command = [
            str(binary),
            "--scene",
            scene,
            "--size",
            size,
            "--scale",
            "1",
            "--snap",
            str(png),
            "--tree",
            str(tree_path),
        ]
        result = subprocess.run(command, cwd=ROOT, text=True, capture_output=True)
        if result.returncode != 0:
            print(f"FAIL {scene}-{size}: exit {result.returncode}: {result.stderr.strip()[-400:]}")
            return 1
        width, height = png_size(png)
        expected = tuple(int(v) for v in size.split("x"))
        tree = json.loads(tree_path.read_text())
        if (width, height) != expected:
            print(f"FAIL {scene}-{size}: PNG {width}x{height} != {size}")
            return 1
        if tree.get("viewport") != [float(expected[0]), float(expected[1])]:
            print(f"FAIL {scene}-{size}: tree viewport {tree.get('viewport')} != {size}")
            return 1
        if tree.get("scale") != 1.0:
            print(f"FAIL {scene}-{size}: tree scale {tree.get('scale')} != 1.0")
            return 1
        artifacts.append(
            {
                "scene": scene,
                "size": size,
                "png": str(png.relative_to(ROOT)),
                "tree": str(tree_path.relative_to(ROOT)),
            }
        )
        print(f"PASS {scene}-{size}")
    (out_dir / "scenes-manifest.json").write_text(json.dumps({"artifacts": artifacts}, indent=2) + "\n")
    print(f"\n{len(artifacts)}/{len(RENDERS)} scene artifacts rendered at scale 1")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
