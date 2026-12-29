"""Safe Minecraft options.txt fullscreen defaults.

Keeps existing per-instance options intact while guaranteeing a valid data
version, fullscreen settings and a clean-start marker. Modpacks that ship
config/modpack_defaults/options.txt (for example via Config Manager) are
handled without triggering Minecraft's unexpected-shutdown fullscreen reset or
Config Manager's two-line Modrinth workaround.
"""
import json
import os
import re
import zipfile
from pathlib import Path

import decksplit as d

MODRINTH_WORKAROUND_MAX_LINES = 2


def _version(raw):
    match = re.search(r"(?m)^version:(\d+)\r?$", raw or "")
    return match.group(1) if match else None


def _nonblank(raw):
    return [line for line in (raw or "").splitlines() if line.strip()]


def _read(path, strict=False):
    if path.is_symlink():
        if strict:
            d.fail(f"Unsafe options.txt link: {path}")
        return None
    if not path.is_file():
        return None
    try:
        return path.read_text(errors="surrogateescape")
    except OSError:
        return None


def _set(raw, key, value):
    line = f"{key}:{value}"
    pattern = r"(?m)^" + re.escape(key) + r":[^\r\n]*"
    new, count = re.subn(pattern, lambda _: line, raw)
    if count:
        return new
    prefix = raw.rstrip("\r\n")
    return (prefix + "\n" if prefix else "") + line + "\n"


def _mc_version(instance):
    components = d.pack_document(instance)["components"]
    return next(
        (
            str(c.get("version") or c.get("cachedVersion") or "")
            for c in components
            if c.get("uid") == "net.minecraft"
        ),
        "",
    )


def _sibling_version(instance, mc_version):
    instances = instance.parent
    if not instances.is_dir():
        return None
    for sibling in sorted(instances.iterdir()):
        if sibling == instance or sibling.name.startswith(".") or sibling.is_symlink():
            continue
        if not sibling.is_dir() or not (sibling / "instance.cfg").is_file():
            continue
        try:
            if _mc_version(sibling) != mc_version:
                continue
            game = d.game_dir(sibling)
        except (RuntimeError, OSError, ValueError, KeyError):
            continue
        version = _version(_read(game / "options.txt"))
        if version:
            return version
    return None


def _jar_version(instance, mc_version):
    if not mc_version:
        return None
    prism = instance.parent.parent
    jar = (
        prism
        / "libraries/com/mojang/minecraft"
        / mc_version
        / f"minecraft-{mc_version}-client.jar"
    )
    if jar.is_symlink() or not jar.is_file():
        return None
    try:
        with zipfile.ZipFile(jar) as archive:
            doc = json.loads(archive.read("version.json"))
        value = doc.get("world_version")
        return str(value) if isinstance(value, int) else None
    except (OSError, ValueError, KeyError, zipfile.BadZipFile):
        return None


def _discover_version(instance, mc_version):
    return _sibling_version(instance, mc_version) or _jar_version(instance, mc_version)


def configure(instance):
    """Apply fullscreen options to one safe Prism instance without losing settings."""
    game = d.game_dir(instance)
    options = game / "options.txt"
    if options.is_symlink():
        d.fail(f"Unsafe options.txt link: {options}")
    mc_version = _mc_version(instance)
    # Old Minecraft only has the fullscreen flag. New calendar-versioned
    # releases support the exclusiveFullscreen option (26.1-pre-2 onward).
    modern = bool(re.match(r"^(?:2[6-9]|[3-9][0-9])\.", mc_version))
    mode = os.environ.get("DECKSPLIT_FULLSCREEN_MODE", "exclusive").lower()
    if mode not in ("exclusive", "borderless"):
        d.fail("DECKSPLIT_FULLSCREEN_MODE must be exclusive or borderless")
    defaults = game / "config/modpack_defaults/options.txt"
    defaults_raw = _read(defaults)
    if defaults_raw is not None and not _version(defaults_raw):
        defaults_raw = None
    existing_raw = _read(options)
    raw = existing_raw
    if raw is None or not _version(raw):
        if raw is None or len(_nonblank(raw)) <= MODRINTH_WORKAROUND_MAX_LINES:
            if defaults_raw is not None:
                raw = defaults_raw
        if raw is None:
            raw = ""
    data_version = _version(raw) or _version(defaults_raw) or _discover_version(
        instance, mc_version
    )
    if data_version and not _version(raw):
        raw = f"version:{data_version}\n" + raw.lstrip("\r\n")
    raw = _set(raw, "fullscreen", "true")
    exclusive = "true" if mode == "exclusive" else "false"
    if modern:
        raw = _set(raw, "exclusiveFullscreen", exclusive)
    # Minecraft 26.x resets fullscreen if the previous startup was interrupted.
    raw = _set(raw, "startedCleanly", "true")
    if raw != existing_raw:
        d.atomic(options, raw.encode(errors="surrogateescape"))
    if defaults_raw is not None:
        updated = _set(defaults_raw, "fullscreen", "true")
        if modern:
            updated = _set(updated, "exclusiveFullscreen", exclusive)
        updated = _set(updated, "startedCleanly", "true")
        if updated != defaults_raw:
            d.atomic(defaults, updated.encode(errors="surrogateescape"))
    return "fullscreen:true" + (
        f", exclusiveFullscreen:{exclusive}" if modern else ""
    )
