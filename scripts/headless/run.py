#!/usr/bin/env python3
"""Run DeckSplit's scripted headless interaction checks.

Fixture scenes use `--scene` with deterministic state and no I/O. M2 catalog and
M3 controller scenes preview live states synthetically; live checks copy
`fixtures/prism-root` and controller replay JSON to temporary directories and
drive the real `--root` catalog worker, controller replay, refresh and preference
persistence without touching repository fixtures.

Usage:
    python3 scripts/headless/run.py [--bin target/debug/decksplit-app] [--out artifacts/m3/final/scripts]
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path

from live_cases import run_live_cases
from support import (
    CONTROLLER_FIXTURES,
    FIXTURE_ROOT,
    ROOT,
    SCRIPTS,
    Tree,
    check,
    dir_digest,
)
from verify_scenes import verify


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
    ("catalog_export_preview", "catalog-pack-picker", "1280x800", "catalog_export_preview"),
    ("catalog_missing_root_blocked", "catalog-missing-root", "1280x800", "no_packs_blocked"),
    ("catalog_missing_root_blocked", "catalog-missing-root", "800x600", "no_packs_blocked"),
    ("catalog_invalid_blocked", "catalog-invalid", "1280x800", "no_packs_blocked"),
    ("catalog_loading_blocked", "catalog-loading", "1280x800", "no_packs_blocked"),
    ("catalog_installing_progress", "catalog-installing", "1280x800", "m3_scene_end"),
    ("catalog_installing_progress", "catalog-installing", "800x600", "m3_scene_end"),
    ("catalog_install_failed_retry", "catalog-install-failed", "1280x800", "catalog_install_retry"),
    ("catalog_install_failed_retry", "catalog-install-failed", "800x600", "m3_scene_end"),
    ("catalog_stale_details", "catalog-stale", "1280x800", "issues_warning"),
    ("catalog_stale_details", "catalog-stale", "800x600", "issues_warning"),
    ("catalog_prefs_error_details", "catalog-prefs-error", "1280x800", "issues_warning"),
    ("catalog_settings_live", "catalog-ready", "1280x800", "catalog_settings_open"),
    ("catalog_settings_live", "catalog-ready", "800x600", "catalog_settings_open"),
    ("controller_conflict", "controller-conflict", "1280x800", "m3_scene_end"),
    ("controller_conflict", "controller-conflict", "800x600", "m3_scene_end"),
    ("controller_port", "controller-port", "1280x800", "m3_scene_end"),
    ("controllers_virtual", "controllers-virtual", "1280x800", "m3_scene_end"),
    ("live_preparing", "live-preparing", "800x600", "m3_scene_end"),
    ("live_running", "live-running", "1280x800", "m3_scene_end"),
    ("live_failed", "live-failed", "1280x800", "m3_scene_end"),
]


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--bin", default=str(ROOT / "target/debug/decksplit-app"))
    parser.add_argument("--out", default=str(ROOT / "artifacts/m3/final/scripts"))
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
    controller_fixtures_before = dir_digest(CONTROLLER_FIXTURES)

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
    controller_fixtures_after = dir_digest(CONTROLLER_FIXTURES)
    if controller_fixtures_after != controller_fixtures_before:
        failures.append(("controller-fixtures", "repository fixtures/controllers was modified by headless checks"))
        print("FAIL controller-fixtures: repository fixtures/controllers was modified", file=sys.stderr)
    print(f"\n{len(manifest)}/{total} scripted headless checks passed")
    if failures:
        for stem, message in failures:
            print(f"  FAILED {stem}: {message}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
