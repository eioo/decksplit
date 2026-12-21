#!/usr/bin/env python3
"""Safe .mrpack export for a Prism base instance.

Prefers Prism's cached original Modrinth archive when its embedded index matches the
instance, otherwise rebuilds a valid archive from the instance's Modrinth index and
game files, or synthesizes a minimal index from mmc-pack.json. Read-only for instance
files; writes only the requested output file atomically.
"""
from __future__ import annotations

import json
import os
import re
import shutil
import stat
import tempfile
import zipfile
from pathlib import Path

import decksplit as d
import decksplit4 as v

try:
    import tomllib
except ModuleNotFoundError:  # pragma: no cover - Python 3.11+ is required by the backend
    tomllib = None

MAX_INDEX_BYTES = 8 * 1024 * 1024
MAX_CACHE_MRPACKS = 2000
LOADER_UIDS = {
    "net.fabricmc.fabric-loader": "fabric-loader",
    "org.quiltmc.quilt-loader": "quilt-loader",
    "net.neoforged.neoforge": "neoforge",
    "net.neoforged": "neoforge",
    "net.minecraftforge": "forge",
}
EXCLUDED_TOP_DIRS = {
    ".decksplit-backups",
    ".fabric",
    ".mods",
    "crash-reports",
    "downloads",
    "local",
    "logs",
    "natives",
    "saves",
    "screenshots",
    "server-resource-packs",
}
EXCLUDED_TOP_FILES = {
    "debug-profile.json",
    "realms_persistence.json",
    "servers.dat",
    "servers.dat_old",
    "session.lock",
    "usercache.json",
}
SKIPPED_DIR_NAMES = {".decksplit-backups", ".index", ".panorama"}


def _is_regular(path: Path) -> bool:
    try:
        meta = path.lstat()
    except OSError:
        return False
    return stat.S_ISREG(meta.st_mode)


def _is_dir(path: Path) -> bool:
    try:
        meta = path.lstat()
    except OSError:
        return False
    return stat.S_ISDIR(meta.st_mode)


def _read_index(instance: Path):
    path = instance / "mrpack" / "modrinth.index.json"
    try:
        meta = path.lstat()
    except OSError as error:
        if isinstance(error, FileNotFoundError):
            return None
        d.fail(f"Cannot inspect mrpack metadata: {error}")
    if stat.S_ISLNK(meta.st_mode):
        d.fail("mrpack/modrinth.index.json is a symlink and was not read")
    if not stat.S_ISREG(meta.st_mode):
        d.fail("mrpack/modrinth.index.json is not a regular file")
    if meta.st_size > MAX_INDEX_BYTES:
        d.fail("mrpack/modrinth.index.json is larger than 8 MiB")
    raw = path.read_bytes()
    try:
        doc = json.loads(raw)
    except ValueError as error:
        d.fail(f"Invalid mrpack/modrinth.index.json: {error}")
    if not isinstance(doc, dict):
        d.fail("Invalid mrpack/modrinth.index.json: expected a JSON object")
    return raw, doc


def _matching_cached_mrpack(prism_dir: Path, index_doc: dict):
    cache = prism_dir / "cache"
    if not _is_dir(cache):
        return None
    candidates = []
    for root, dirs, files in os.walk(cache, followlinks=False):
        root_path = Path(root)
        dirs[:] = sorted(
            name
            for name in dirs
            if not (root_path / name).is_symlink()
        )
        for name in sorted(files):
            if not name.lower().endswith(".mrpack"):
                continue
            path = root_path / name
            if not _is_regular(path):
                continue
            candidates.append(path)
            if len(candidates) >= MAX_CACHE_MRPACKS:
                break
        if len(candidates) >= MAX_CACHE_MRPACKS:
            break
    for path in candidates:
        try:
            with zipfile.ZipFile(path) as archive:
                try:
                    info = archive.getinfo("modrinth.index.json")
                except KeyError:
                    continue
                if info.file_size > MAX_INDEX_BYTES:
                    continue
                candidate = json.loads(archive.read(info).decode("utf-8"))
                if candidate == index_doc:
                    return path
        except (OSError, ValueError, UnicodeDecodeError, zipfile.BadZipFile, NotImplementedError, RuntimeError):
            continue
    return None


def _safe_relative(value: str):
    if not isinstance(value, str) or not value or "\x00" in value:
        return None
    parts = value.split("/")
    if any(part in ("", ".", "..") for part in parts):
        return None
    return value


def _index_file_paths(index_doc: dict) -> set[str]:
    result = set()
    files = index_doc.get("files")
    if not isinstance(files, list):
        return result
    for item in files:
        if isinstance(item, dict):
            rel = _safe_relative(item.get("path"))
            if rel is not None:
                result.add(rel)
    return result


def _synth_index(root: Path, instance: Path, game: Path) -> dict:
    try:
        pack_doc = d.pack_document(instance)
    except (OSError, ValueError, RuntimeError) as error:
        d.fail(f"Cannot read Prism pack metadata for export: {error}")
    dependencies = {}
    for component in pack_doc.get("components", []):
        if not isinstance(component, dict):
            continue
        uid = component.get("uid")
        version = component.get("version") or component.get("cachedVersion")
        if not isinstance(version, str) or not version.strip():
            continue
        version = version.strip()
        if uid == "net.minecraft":
            dependencies["minecraft"] = version
        elif uid in LOADER_UIDS:
            dependencies[LOADER_UIDS[uid]] = version
    if "minecraft" not in dependencies:
        d.fail("Cannot export .mrpack: mmc-pack.json has no Minecraft version.")
    files = []
    index_dir = game / "mods" / ".index"
    if tomllib is not None and _is_dir(index_dir):
        for entry in sorted(index_dir.iterdir()):
            if entry.suffix != ".toml" or not _is_regular(entry):
                continue
            try:
                doc = tomllib.loads(entry.read_text(encoding="utf-8"))
            except (OSError, ValueError, UnicodeDecodeError, tomllib.TOMLDecodeError):
                continue
            filename = doc.get("filename")
            download = doc.get("download")
            if not isinstance(filename, str) or not isinstance(download, dict):
                continue
            if Path(filename).name != filename or filename in (".", ".."):
                continue
            if not (game / "mods" / filename).is_file() or (game / "mods" / filename).is_symlink():
                continue
            url = download.get("url")
            hash_value = download.get("hash")
            hash_format = download.get("hash-format", "sha512")
            if not isinstance(url, str) or not url.startswith(("https://", "http://")):
                continue
            if not isinstance(hash_value, str) or not hash_value:
                continue
            if not isinstance(hash_format, str) or hash_format not in ("sha1", "sha256", "sha512"):
                hash_format = "sha512"
            side = str(doc.get("side", "both")).lower()
            client = side in ("client", "both")
            server = side in ("server", "both")
            try:
                size = (game / "mods" / filename).stat().st_size
            except OSError:
                size = 0
            item = {
                "path": "mods/" + filename,
                "hashes": {hash_format: hash_value},
                "env": {"client": client, "server": server},
                "downloads": [url],
            }
            if size > 0:
                item["fileSize"] = size
            files.append(item)
    name = d.get_name(instance) or instance.name
    version_id = dependencies["minecraft"]
    return {
        "formatVersion": 1,
        "game": "minecraft",
        "versionId": version_id,
        "name": name,
        "files": files,
        "dependencies": dependencies,
    }


def _write_zip(temp: Path, index_doc: dict, index_raw: bytes | None, game: Path) -> None:
    index_bytes = index_raw if index_raw is not None else (
        json.dumps(index_doc, ensure_ascii=False, indent=2) + "\n"
    ).encode("utf-8")
    indexed = _index_file_paths(index_doc)
    with zipfile.ZipFile(temp, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=6) as archive:
        archive.writestr("modrinth.index.json", index_bytes)
        for root, dirs, files in os.walk(game, followlinks=False):
            root_path = Path(root)
            rel_root = root_path.relative_to(game)
            kept_dirs = []
            for name in sorted(dirs):
                if name in SKIPPED_DIR_NAMES or (root_path / name).is_symlink():
                    continue
                if rel_root == Path(".") and (name in EXCLUDED_TOP_DIRS or name.startswith(".")):
                    continue
                kept_dirs.append(name)
            dirs[:] = kept_dirs
            for name in sorted(files):
                if rel_root == Path(".") and (name in EXCLUDED_TOP_FILES or name.startswith(".")):
                    continue
                path = root_path / name
                if not _is_regular(path):
                    continue
                rel = (rel_root / name).as_posix()
                if rel in indexed:
                    continue
                archive.write(path, "overrides/" + rel)


def _atomic_mrpack(output: Path, write) -> None:
    output = Path(output)
    parent = output.parent
    if output.is_symlink():
        d.fail(f"Refusing to overwrite symlink export path: {output}")
    if output.exists() and not output.is_file():
        d.fail(f"Export path is not a regular file: {output}")
    if parent.is_symlink() or (parent.exists() and not parent.is_dir()):
        d.fail(f"Unsafe export directory: {parent}")
    parent.mkdir(parents=True, exist_ok=True)
    fd, temp_name = tempfile.mkstemp(prefix=".decksplit-mrpack-", dir=parent)
    os.close(fd)
    temp = Path(temp_name)
    try:
        write(temp)
        with temp.open("rb") as handle:
            os.fsync(handle.fileno())
        os.chmod(temp, 0o644)
        os.replace(temp, output)
    finally:
        if temp.exists():
            try:
                temp.unlink()
            except OSError:
                pass


def _default_output(root: Path, instance: Path, base_id: str, index_doc: dict) -> Path:
    name = index_doc.get("name") if isinstance(index_doc.get("name"), str) else ""
    if not name:
        name = d.get_name(instance) or base_id
    version = index_doc.get("versionId") if isinstance(index_doc.get("versionId"), str) else ""
    stem = re.sub(r"[^A-Za-z0-9._ -]+", "_", f"{name}-{version}".strip("-"))
    stem = stem.strip(" ._-")[:120].strip(" ._-") or "modpack"
    exports = root / "exports"
    if exports.is_symlink():
        d.fail("Unsafe exports directory link")
    return exports / (stem + ".mrpack")


def export_mrpack(root: Path, base_id: str, output: Path | None = None):
    """Export a base Prism instance as .mrpack; return (path, source)."""
    instance = v.validate_base(root, base_id)
    game = d.game_dir(instance)
    loaded = _read_index(instance)
    if loaded is not None:
        index_raw, index_doc = loaded
        cached = _matching_cached_mrpack(v.prism(root), index_doc)
        target = Path(output).expanduser() if output is not None else _default_output(
            root, instance, base_id, index_doc
        )
        if cached is not None:
            def copy_cached(temp: Path):
                with cached.open("rb") as source, temp.open("wb") as destination:
                    shutil.copyfileobj(source, destination, length=1024 * 1024)
            _atomic_mrpack(target, copy_cached)
            return target, "prism-cache"
        def rebuild(temp: Path):
            _write_zip(temp, index_doc, index_raw, game)
        _atomic_mrpack(target, rebuild)
        return target, "rebuilt"
    index_doc = _synth_index(root, instance, game)
    target = Path(output).expanduser() if output is not None else _default_output(
        root, instance, base_id, index_doc
    )
    def generate(temp: Path):
        _write_zip(temp, index_doc, None, game)
    _atomic_mrpack(target, generate)
    return target, "generated"
