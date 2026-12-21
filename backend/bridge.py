#!/usr/bin/env python3
"""DeckSplit maintained explicit-player bridge (M5).

Non-GUI adapter over the maintained v0.4.3 backend. It keeps the legacy `decksplit4.py`
launch/management paths intact while adding explicit-alias commands that do not infer a
PartyDeck profile from HOME and do not require a PartyDeck handler/.pd2 registration.

Protocol: stdout carries versioned JSON objects for prepare/launch-player events (one per line),
or one JSON document for list-packs --json / diagnose --json. Human logs and child output go to
stderr. Secrets/account JSON/token values are never emitted. See BRIDGE-PROTOCOL.md.
"""
from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
import time
import zipfile
from pathlib import Path

import decksplit as d
import decksplit4 as v
import mrpack

SCHEMA_VERSION = 1
BRIDGE_VERSION = "0.4.3-bridge.2"
ALIAS_RE = re.compile(r"^[A-Za-z0-9_]{3,16}$")
HOST_RE = re.compile(r"^[A-Za-z0-9](?:[A-Za-z0-9.-]{0,251}[A-Za-z0-9])?$")
ACCOUNT_RE = re.compile(r"^[A-Za-z0-9_]{3,16}$")


class BridgeError(RuntimeError):
    def __init__(self, code: str, message: str):
        super().__init__(message)
        self.code = code


def emit(event: str, **fields) -> None:
    payload = {"schema_version": SCHEMA_VERSION, "event": event}
    payload.update(fields)
    print(json.dumps(payload, ensure_ascii=False, separators=(",", ":")), flush=True)


def validate_alias(alias: str) -> str:
    if not ALIAS_RE.fullmatch(alias or ""):
        raise BridgeError(
            "invalid-alias",
            "Player alias must be 3-16 ASCII letters, digits or underscores.",
        )
    if alias.lower() == "guest":
        raise BridgeError("invalid-alias", "Guest is not a persistent player alias.")
    return alias


def validate_server_arg(server: str | None) -> str | None:
    if server is None:
        return None
    if any(ord(c) < 33 or ord(c) == 127 for c in server):
        raise BridgeError("invalid-server", "Server address must not contain whitespace or control characters.")
    if server == "":
        return ""
    if len(server) > 255 or server.startswith("-"):
        raise BridgeError("invalid-server", "Invalid server address.")
    if ":" in server:
        host, raw_port = server.rsplit(":", 1)
        if not host or not HOST_RE.fullmatch(host) or not raw_port.isdigit():
            raise BridgeError("invalid-server", "Server address must be host or host:port.")
        if not 1 <= int(raw_port) <= 65535:
            raise BridgeError("invalid-server", "Server port must be 1-65535.")
    elif not HOST_RE.fullmatch(server):
        raise BridgeError("invalid-server", "Invalid server host.")
    return server


def validate_account_arg(account: str | None) -> str | None:
    if account is not None and not ACCOUNT_RE.fullmatch(account):
        raise BridgeError(
            "invalid-account",
            "Account profile name must be 3-16 ASCII letters, digits or underscores.",
        )
    return account


def resolve_root(raw: Path) -> Path:
    root = raw.expanduser().resolve()
    if not root.is_dir():
        raise BridgeError("root-missing", f"Managed root folder not found: {root}")
    return root


def read_state(root: Path, required: bool = False):
    path = root / "decksplit-v4.json"
    if not path.is_file() or path.is_symlink():
        if required:
            raise BridgeError("state-missing", "Legacy decksplit-v4.json is missing or unsafe.")
        return None
    try:
        cfg = json.loads(path.read_text())
    except (OSError, ValueError) as error:
        raise BridgeError("state-invalid", f"Cannot read decksplit-v4.json: {error}") from error
    if not isinstance(cfg, dict) or cfg.get("schema") != 4 or not isinstance(cfg.get("packs"), dict):
        raise BridgeError("state-invalid", "Unsupported decksplit-v4.json schema; no files changed.")
    return cfg


def initial_state(root: Path) -> dict:
    prism = root / "PrismLauncher"
    exe = d.find_existing_exe(prism, ("PrismLauncher", "prismlauncher"))
    return {"schema": 4, "packs": {}, "prism_exe": exe}


def pack_version(instance: Path) -> str:
    try:
        components = d.pack_document(instance).get("components", [])
    except (OSError, ValueError, RuntimeError):
        return "unknown"
    for component in components:
        if isinstance(component, dict) and component.get("uid") == "net.minecraft":
            value = component.get("version") or component.get("cachedVersion")
            if isinstance(value, str) and value:
                return value
    return "unknown"


def base_catalog(root: Path, cfg: dict) -> list[dict]:
    registered = set(cfg.get("packs", {}).keys())
    result = []
    for base_id, name in v.bases(root, cfg):
        instance = root / "PrismLauncher" / "instances" / base_id
        try:
            controlify = bool(v.has_controlify(instance))
        except (OSError, ValueError):
            controlify = False
        result.append(
            {
                "base_id": base_id,
                "display_name": name,
                "version": pack_version(instance),
                "controlify": controlify,
                "registered": base_id in registered,
            }
        )
    return result


def run_ensure_fullscreen(root: Path) -> int:
    updated = v.configure_all_fullscreen(root)
    emit("fullscreen", updated=sorted(updated))
    return 0


def diagnostic(root: Path) -> dict:
    cfg = read_state(root)
    prism = root / "PrismLauncher"
    exe = None
    if prism.is_dir() and not prism.is_symlink():
        matches = [n for n in ("PrismLauncher", "prismlauncher") if (prism / n).is_file() and os.access(prism / n, os.X_OK)]
        if len(matches) == 1:
            exe = matches[0]
    accounts_present = (prism / "accounts.json").is_file() and not (prism / "accounts.json").is_symlink()
    payload = {
        "schema_version": SCHEMA_VERSION,
        "bridge_version": BRIDGE_VERSION,
        "root": str(root),
        "prism_dir": prism.is_dir() and not prism.is_symlink(),
        "prism_exe": exe,
        "state_present": cfg is not None,
        "state_schema": cfg.get("schema") if cfg else None,
        "pack_count": len(cfg.get("packs", {})) if cfg else 0,
        "registered_player_count": sum(
            len(pack.get("players", {})) for pack in (cfg or {}).get("packs", {}).values()
            if isinstance(pack, dict) and isinstance(pack.get("players"), dict)
        ),
        "accounts_present": accounts_present,
        "controlify_overrides_present": (root / v.CONTROLIFY_FILE).is_file(),
    }
    return payload


def normalize_pack(root: Path, cfg: dict, base_id: str, server: str) -> dict:
    base = v.validate_base(root, base_id)
    pack = cfg["packs"].get(base_id)
    name = d.get_name(base) or base_id
    code = v.key(str(root), base_id)
    safe = re.sub(r"[^A-Za-z0-9 ._-]", "_", name).strip(" .")[:60] or "Minecraft"
    if pack is None:
        pack = {
            "key": code,
            "base": base_id,
            "name": name,
            "handler": f"{safe} - DeckSplit {code[:6]}",
            "players": {},
            "server": server,
        }
        cfg["packs"][base_id] = pack
        v.save(root, cfg)
        return pack
    if not isinstance(pack, dict):
        raise BridgeError("state-invalid", "Invalid pack entry in decksplit-v4.json.")
    changed = False
    for field, value in (
        ("key", code),
        ("base", base_id),
        ("name", name),
        ("handler", f"{safe} - DeckSplit {code[:6]}"),
        ("players", {}),
    ):
        if field not in pack:
            pack[field] = value
            changed = True
    if changed:
        v.save(root, cfg)
    return pack


def player_instance_running(root: Path, dest: Path) -> bool:
    existing = os.fsencode(str(dest))
    for proc, name in d.live_processes():
        if name not in ("java", "javaw"):
            continue
        try:
            cmd = (proc / "cmdline").read_bytes()
            cwd = os.readlink(proc / "cwd")
        except OSError:
            continue
        if existing in cmd or cwd == str(dest) or cwd.startswith(str(dest) + "/"):
            return True
    return False


def java_running(root: Path, dest: Path, runtime: Path, lister=None) -> bool:
    prefixes = [os.fsencode(str(dest)), os.fsencode(str(runtime))]
    for proc, name in (lister or d.live_processes)():
        if name not in ("java", "javaw"):
            continue
        try:
            cmd = (proc / "cmdline").read_bytes()
        except OSError:
            cmd = b""
        locations = []
        for link in ("cwd", "exe"):
            try:
                locations.append(os.fsencode(os.readlink(proc / link)))
            except OSError:
                pass
        if any(prefix in cmd for prefix in prefixes):
            return True
        for value in locations:
            if any(value == prefix or value.startswith(prefix + b"/") for prefix in prefixes):
                return True
    return False


def wait_for_java(root: Path, dest: Path, runtime: Path, sleep=time.sleep, lister=None) -> None:
    while java_running(root, dest, runtime, lister=lister):
        sleep(0.1)


def prepare_player_locked(root: Path, base_id: str, alias: str, server=None, account=None) -> dict:
    v.desktop_prism_closed(root)
    ident = v.player_id(base_id, alias)
    prism = v.prism(root)
    existing = prism / "instances" / ident
    if existing.exists() and player_instance_running(root, existing):
        raise BridgeError("player-running", "This player instance is already running outside DeckSplit.")
    warnings = []
    with v.cfg_lock(root):
        cfg = read_state(root)
        if cfg is None:
            cfg = initial_state(root)
            v.save(root, cfg)
        if base_id not in {item_id for item_id, _ in v.bases(root, cfg)}:
            raise BridgeError(
                "invalid-base",
                "Choose a base modpack instance, not a generated or unmanaged player instance.",
            )
        pack = normalize_pack(root, cfg, base_id, server or "")
        entry, dest = v.ensure_player(root, pack, alias)
        v.save(root, cfg)
        v.synchronize(root, pack, entry, dest)
        v.save(root, cfg)
        v.configure_all_fullscreen(root)
        has_controlify = v.has_controlify(dest)
        if has_controlify:
            updated = v.apply_controlify_overrides(root, dest)
            if updated:
                print(f"DeckSplit: {alias}: updated {updated} Controlify profile(s)", file=sys.stderr, flush=True)
        else:
            warning = v.recommend_controlify(dest)
            warnings.append(warning)
            v.warning(root, warning, notify=False)
        selected, aid = d.choose_launch_account(prism, account if account is not None else alias)
        if account is not None and selected != account:
            raise BridgeError("account-not-found", "Requested Prism account was not found.")
        d.set_instance_account(dest, aid)
        fullscreen = v.configure_fullscreen(dest)
        v.match_slot_size(dest)
        runtime_dir = v.runtime(root, pack, entry, dest)
        address = pack.get("server", "") if server is None else server
        v.check_server(address)
        argv = [
            str(prism / cfg["prism_exe"]),
            "--dir",
            str(runtime_dir),
            "--launch",
            entry["id"],
            "--profile",
            selected,
            "--offline",
            alias,
        ]
        if address:
            argv += ["--server", address]
        return {
            "base_id": base_id,
            "player_alias": alias,
            "instance_id": entry["id"],
            "dest": dest,
            "runtime_dir": runtime_dir,
            "argv": argv,
            "controlify_detected": has_controlify,
            "fullscreen": fullscreen,
            "warnings": warnings,
        }


def prepared_fields(prepared: dict) -> dict:
    return {
        "bridge_version": BRIDGE_VERSION,
        "base_id": prepared["base_id"],
        "player_alias": prepared["player_alias"],
        "instance_id": prepared["instance_id"],
        "controlify_detected": prepared["controlify_detected"],
        "fullscreen": prepared["fullscreen"],
        "warnings": prepared["warnings"],
    }


def terminate_code(returncode: int) -> tuple[int, int | None]:
    if returncode < 0:
        signal = -returncode
        return 128 + signal, signal
    return returncode, None


def launch_player(root: Path, base_id: str, alias: str, server=None, account=None) -> int:
    validate_alias(alias)
    validate_server_arg(server)
    validate_account_arg(account)
    ident = v.player_id(base_id, alias)
    with v.lock(root / "v4-locks" / (ident + ".lock"), True):
        prepared = prepare_player_locked(root, base_id, alias, server=server, account=account)
        emit("prepared", **prepared_fields(prepared))
        emit(
            "starting",
            base_id=base_id,
            player_alias=alias,
            instance_id=prepared["instance_id"],
        )
        try:
            proc = subprocess.Popen(
                prepared["argv"],
                cwd=prepared["runtime_dir"],
                stdout=sys.stderr,
                stderr=sys.stderr,
            )
        except OSError as error:
            raise BridgeError("launch-failed", f"Cannot start Prism executable: {error}") from error
        emit("child_started", pid=proc.pid)
        raw_code = proc.wait()
        wait_for_java(root, prepared["dest"], prepared["runtime_dir"])
        code, signal = terminate_code(raw_code)
        emit("exited", exit_code=code, signal=signal)
        return code


def prepare_command(root: Path, base_id: str, alias: str, server=None, account=None) -> int:
    validate_alias(alias)
    validate_server_arg(server)
    validate_account_arg(account)
    ident = v.player_id(base_id, alias)
    with v.lock(root / "v4-locks" / (ident + ".lock"), True):
        prepared = prepare_player_locked(root, base_id, alias, server=server, account=account)
        emit("prepared", **prepared_fields(prepared))
    return 0


def write_launch_error(root: Path, message: str) -> None:
    try:
        logs = root / "v4-logs"
        logs.mkdir(exist_ok=True)
        with (logs / "launch-errors.log").open("a") as handle:
            handle.write(time.strftime("%Y-%m-%d %H:%M:%S") + " " + message + "\n")
    except OSError:
        pass


def run_export(root: Path, base_id: str, output=None) -> int:
    cfg = read_state(root) or {"schema": 4, "packs": {}}
    if base_id not in {item_id for item_id, _ in v.bases(root, cfg)}:
        raise BridgeError(
            "invalid-base",
            "Choose a base modpack instance, not a generated or unmanaged player instance.",
        )
    try:
        path, source = mrpack.export_mrpack(root, base_id, output)
    except (RuntimeError, OSError, ValueError, KeyError, zipfile.BadZipFile) as error:
        raise BridgeError("export-failed", str(error)) from error
    emit("exported", base_id=base_id, path=str(path), source=source)
    return 0


def run_list(root: Path, as_json: bool) -> int:
    cfg = read_state(root) or {"schema": 4, "packs": {}}
    packs = base_catalog(root, cfg)
    if as_json:
        print(json.dumps({"schema_version": SCHEMA_VERSION, "bridge_version": BRIDGE_VERSION, "packs": packs}, ensure_ascii=False))
    else:
        for item in packs:
            suffix = " (registered)" if item["registered"] else ""
            controlify = "controlify" if item["controlify"] else "no-controlify"
            print(f"{item['base_id']} {item['display_name']} [{item['version']}] {controlify}{suffix}")
    return 0


def run_diagnose(root: Path, as_json: bool) -> int:
    payload = diagnostic(root)
    if as_json:
        print(json.dumps(payload, ensure_ascii=False))
    else:
        for key, value in payload.items():
            print(f"{key}: {value}")
    return 0


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=d.DEFAULT_ROOT)
    sub = parser.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("list-packs")
    p.add_argument("--json", action="store_true")
    p = sub.add_parser("prepare")
    p.add_argument("--base-id", required=True)
    p.add_argument("--player-alias", required=True)
    p.add_argument("--server")
    p.add_argument("--account")
    p = sub.add_parser("launch-player")
    p.add_argument("--base-id", required=True)
    p.add_argument("--player-alias", required=True)
    p.add_argument("--server")
    p.add_argument("--account")
    p = sub.add_parser("diagnose")
    p.add_argument("--json", action="store_true")
    p = sub.add_parser("export-mrpack")
    p.add_argument("--base-id", required=True)
    p.add_argument("--output", type=Path)
    sub.add_parser("ensure-fullscreen")
    args = parser.parse_args(argv)
    structured = args.cmd in ("prepare", "launch-player", "export-mrpack", "ensure-fullscreen") or getattr(
        args, "json", False
    )
    root = None
    try:
        root = resolve_root(args.root)
        if args.cmd == "list-packs":
            return run_list(root, args.json)
        if args.cmd == "diagnose":
            return run_diagnose(root, args.json)
        if args.cmd == "export-mrpack":
            return run_export(root, args.base_id, args.output)
        if args.cmd == "ensure-fullscreen":
            return run_ensure_fullscreen(root)
        if args.cmd == "prepare":
            return prepare_command(root, args.base_id, args.player_alias, args.server, args.account)
        if args.cmd == "launch-player":
            return launch_player(root, args.base_id, args.player_alias, args.server, args.account)
        raise BridgeError("unknown-command", "Unsupported bridge command.")
    except BridgeError as error:
        if structured:
            emit("error", code=error.code, message=str(error))
        print(f"DeckSplit bridge: {error}", file=sys.stderr, flush=True)
        if args.cmd == "launch-player" and root is not None:
            write_launch_error(root, str(error))
        return 1
    except (RuntimeError, OSError, ValueError, KeyError) as error:
        if structured:
            emit("error", code="runtime-error", message=str(error))
        print(f"DeckSplit bridge: {error}", file=sys.stderr, flush=True)
        if args.cmd == "launch-player" and root is not None:
            write_launch_error(root, str(error))
        return 1


if __name__ == "__main__":
    sys.exit(main())
