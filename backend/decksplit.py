#!/usr/bin/env python3
"""SteamOS Minecraft split-screen setup using upstream Prism and PartyDeck."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shlex
import shutil
import stat
import struct
import subprocess
import sys
import tarfile
import tempfile
import time
import urllib.request
import zipfile
import zlib

DEFAULT_ROOT = Path.home() / "partydeck-minecraft"
NAME = "Minecraft Split-screen"
TEMPLATE = {
    "name": NAME, "author": "", "version": "0.3.3", "info": "",
    "spec_ver": 3, "path_gameroot": "", "runtime": "", "exec": "launch.sh",
    "args": "", "env": "", "sdl2_override": "No", "pause_between_starts": None,
    "use_mangohud": False, "use_goldberg": False, "ps_xinput": True,
    "steam_appid": None, "game_null_paths": [],
    "overrides": {"vertical_two_player": False, "profile_unique_dirs": True},
}
REPOS = {
    "prism": ("PrismLauncher/PrismLauncher", re.compile(
        r"^PrismLauncher-Linux-(?:x86_64-)?Qt6-Portable-.*\.tar\.gz$", re.I)),
    "partydeck": ("partydeck/partydeck", re.compile(
        r"^partydeck-.*-SteamOS-x86_64\.tar\.gz$", re.I)),
}

def fail(message):
    raise RuntimeError(message)

def atomic(path, data, mode=0o600):
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    fd, temp = tempfile.mkstemp(prefix=".decksplit-", dir=path.parent)
    try:
        with os.fdopen(fd, "wb") as file:
            file.write(data)
            file.flush()
            os.fsync(file.fileno())
        os.chmod(temp, mode)
        os.replace(temp, path)
    finally:
        if os.path.exists(temp):
            os.unlink(temp)

def write_json(path, value):
    atomic(path, (json.dumps(value, indent=2, ensure_ascii=False) + "\n").encode())

def load(root):
    return json.loads((root / "decksplit.json").read_text())

def prompt(question, default=""):
    result = input(question + (f" [{default}]" if default else "") + ": ").strip()
    return result or default

def yes(question, default=False):
    return prompt(question + " (y/n)", "y" if default else "n").lower() in ("y", "yes")

def request(url):
    return urllib.request.urlopen(urllib.request.Request(url, headers={
        "User-Agent": "Minecraft-DeckSplit/0.1",
        "Accept": "application/vnd.github+json" if "api.github.com" in url else "*/*",
    }), timeout=60)

def pick_asset(releases, pattern, tag=None):
    for release in releases:
        if release.get("draft") or release.get("prerelease"):
            continue
        version = release.get("tag_name", "")
        if tag and version != tag:
            continue
        if not re.fullmatch(r"v?\d+(?:\.\d+)+(?:-[a-zA-Z0-9.]+)?", version) or "999999" in version:
            continue
        assets = [a for a in release.get("assets", []) if pattern.fullmatch(a["name"])]
        if len(assets) == 1:
            return release, assets[0]
        if len(assets) > 1:
            fail(f"Ambiguous assets in {version}; use a local archive.")
    fail("No matching stable x86-64 archive found; supply a local archive.")

def download(kind, dest, tag=None):
    repo, pattern = REPOS[kind]
    with request(f"https://api.github.com/repos/{repo}/releases?per_page=50") as response:
        releases = json.load(response)
    release, asset = pick_asset(releases, pattern, tag)
    url = asset["browser_download_url"]
    if not url.startswith(f"https://github.com/{repo}/releases/download/"):
        fail("Unexpected download origin")
    target = dest / asset["name"]
    print(f"Downloading {kind}: {release['tag_name']} ({asset['name']})", flush=True)
    h = hashlib.sha256()
    with request(url) as response, target.open("wb") as output:
        while chunk := response.read(1024 * 1024):
            h.update(chunk)
            output.write(chunk)
    digest = asset.get("digest")
    if digest and digest != "sha256:" + h.hexdigest():
        fail("Downloaded archive digest mismatch")
    if asset.get("size") and target.stat().st_size != asset["size"]:
        fail("Downloaded archive size mismatch")
    print("SHA256:", h.hexdigest(), "(upstream digest verified)" if digest else "(no upstream digest supplied)")
    return target, release["tag_name"]

def extract(archive, target, executable):
    if target.exists():
        fail(f"Refusing to overwrite {target}")
    if not hasattr(tarfile, "data_filter"):
        fail("Python needs tarfile.data_filter (updated Python 3.11+ / 3.12+).")
    with tempfile.TemporaryDirectory(dir=target.parent, prefix=".extract-") as temp:
        stage = Path(temp)
        with tarfile.open(archive, "r:*") as tar:
            tar.extractall(stage, filter="data")
        matches = [p for p in stage.rglob("*") if p.name in executable and p.is_file()
                   and os.access(p, os.X_OK)]
        # Choose the shallowest executable, not an embedded copy.
        if not matches:
            fail(f"No executable {executable} in archive")
        depth = min(len(p.parts) for p in matches)
        matches = [p for p in matches if len(p.parts) == depth]
        if len(matches) != 1:
            fail("Ambiguous application archive layout")
        source = matches[0].parent
        exe_name = matches[0].name
        # The portable distributions place the executable in their app directory.
        shutil.move(str(source), str(target))
    return exe_name

def live_processes(proc_root=Path("/proc")):
    """Yield same-user live processes; exited children cannot write files."""
    for path in proc_root.glob("[0-9]*"):
        if not path.name.isdigit():
            continue
        try:
            if path.stat().st_uid != os.getuid():
                continue
            status = (path / "stat").read_text()
            state = status.rsplit(")", 1)[1].split()[0]
            if state in {"Z", "X", "x"}:
                continue
            name = (path / "comm").read_text().strip().lower()
        except (OSError, IndexError):
            continue
        yield path, name

def proc_names():
    return {name for _, name in live_processes()}

def blocking_processes(root, proc_root=Path("/proc")):
    blocked = []
    root_bytes = os.fsencode(root.resolve())
    for path, name in live_processes(proc_root):
        if name in {"prismlauncher", "partydeck"}:
            blocked.append((int(path.name), name))
        elif name in {"java", "javaw"}:
            try:
                cmd = (path / "cmdline").read_bytes()
            except OSError:
                # A live Java process whose arguments are inaccessible is
                # conservatively treated as a possible game.
                blocked.append((int(path.name), name))
                continue
            locations = [cmd]
            for link in ("cwd", "exe"):
                try:
                    locations.append(os.fsencode(os.readlink(path / link)))
                except OSError:
                    pass
            minecraft = any(term in cmd.lower() for term in
                (b"minecraft", b"prismlauncher", b"multimc", b"knotclient",
                 b"game-0/", b"game-1/", b"game-2/", b"game-3/"))
            if not cmd or minecraft or any(root_bytes + b"/" in v or v == root_bytes for v in locations):
                blocked.append((int(path.name), name))
    return sorted(blocked)

def require_closed(root):
    blocked = blocking_processes(root)
    if blocked:
        details = "\n".join(f"{name} (PID {pid})" for pid, name in blocked)
        fail("Close these running applications before modifying instance files:\n"
             + details + "\n\nClose them normally, then retry. If they have no visible "
             "window, open KDE System Monitor and search for the PID shown.")

def get_name(path):
    try:
        for line in (path / "instance.cfg").read_text().splitlines():
            if line.startswith("name="):
                return line[5:].strip().strip('"')
    except OSError:
        pass
    return ""

def instance_dir(root, ident):
    if not ident or ident in (".", "..") or Path(ident).name != ident:
        fail("Invalid instance ID")
    p = root / "instances" / ident
    if p.is_symlink() or not p.is_dir() or not (p / "instance.cfg").is_file():
        fail(f"Missing instance {p}")
    return p

def instance_absent(prism, ident):
    # Distinguish an absent legacy directory from a corrupt one. Never follow links.
    if not ident or ident in (".", "..") or Path(ident).name != ident:
        fail("Invalid instance ID")
    path = prism / "instances" / ident
    return not path.exists() and not path.is_symlink()

def game_dir(instance):
    for name in ("minecraft", ".minecraft"):
        p = instance / name
        if p.is_dir() and not p.is_symlink():
            return p
    fail(f"Start Minecraft once in Prism to create its game directory: {instance.name}")

def base_id(prism):
    if not (prism/"instances").is_dir():
        fail("No instances found. Open Prism and create P1 first.")
    candidates = [p.name for p in (prism / "instances").iterdir()
                  if p.is_dir() and not p.is_symlink() and get_name(p) == "P1"]
    if len(candidates) != 1:
        fail("Create exactly one Prism instance named P1, launch once, then close Prism.")
    return candidates[0]

def reject_links(path):
    if path.is_symlink() or any(p.is_symlink() for p in path.rglob("*")):
        fail(f"Symlinks not supported in managed directory: {path}")

def clone(prism, source_id, target_id):
    source = instance_dir(prism, source_id)
    dest = prism / "instances" / target_id
    if dest.exists():
        fail(f"Refusing to replace existing instance {target_id}")
    reject_links(source)
    ignore_names = {"saves", "logs", "crash-reports", "screenshots", "downloads",
                    "server-resource-packs", "session.lock", "usercache.json",
                    "realms_persistence.json", "servers.dat", "servers.dat_old",
                    ".decksplit-backups", "natives"}
    with tempfile.TemporaryDirectory(dir=dest.parent, prefix=".clone-") as temp:
        p = Path(temp) / "instance"
        shutil.copytree(source, p, ignore=shutil.ignore_patterns(*ignore_names))
        cfg = p / "instance.cfg"
        raw = cfg.read_text()
        raw = re.sub(r"(?m)^name=.*$", "name=" + target_id, raw)
        atomic(cfg, raw.encode())
        if get_name(p) != target_id:
            fail("Could not rename copied instance")
        os.rename(p, dest)
    return dest

def manifest(path):
    if not path.exists():
        return {}
    if not path.is_dir():
        fail(f"Expected directory: {path}")
    if path.is_symlink():
        fail("Refusing symlink directory")
    result = {}
    for p in sorted(path.rglob("*")):
        if p.is_symlink():
            fail(f"Refusing symlink: {p}")
        if p.is_file():
            h = hashlib.sha256()
            with p.open("rb") as f:
                while data := f.read(1024 * 1024):
                    h.update(data)
            result[p.relative_to(path).as_posix()] = h.hexdigest()
        elif not p.is_dir():
            fail(f"Unsupported special file: {p}")
    return result

def sync_mods(source, target):
    wanted = manifest(source)
    old = manifest(target)
    if old == wanted:
        return False
    if target.exists():
        backup_dir = target.parent / ".decksplit-backups"
        backup_dir.mkdir(exist_ok=True)
        if backup_dir.is_symlink():
            fail("Unsafe backup directory")
        backup = backup_dir / f"mods-{time.time_ns()}"
        shutil.copytree(target, backup)
        print(f"Previous mods backed up: {backup}", flush=True)
    target.mkdir(exist_ok=True)
    # Copy changed contents first; remove obsolete files only after all copies succeed.
    for rel, digest in wanted.items():
        if old.get(rel) == digest:
            continue
        p = target / rel
        if p.exists() and not p.is_file():
            fail(f"File/directory conflict: {p}")
        atomic(p, (source / rel).read_bytes(), 0o644)
    for rel in old.keys() - wanted.keys():
        (target / rel).unlink()
    if manifest(target) != wanted:
        fail("Mod sync verification failed; restore from backup if required")
    return True

def pack_hash(instance):
    data = json.loads((instance / "mmc-pack.json").read_text())
    return hashlib.sha256(json.dumps(data, sort_keys=True).encode()).hexdigest()

def pack_document(instance):
    path = instance / "mmc-pack.json"
    if path.is_symlink():
        fail("Unsafe mmc-pack.json link")
    doc = json.loads(path.read_text())
    if not isinstance(doc,dict) or not isinstance(doc.get("components",[]),list):
        fail("Invalid Prism component metadata")
    return doc

def pack_signature(instance):
    """Prism rewrites cached labels/dependencies; only compare effective choices."""
    doc = pack_document(instance)
    components = []
    for component in doc.get("components",[]):
        if not isinstance(component,dict):
            fail("Invalid Prism component")
        item = {k:v for k,v in component.items() if not k.startswith("cached")}
        # Custom/non-pinned components may expose only cachedVersion.
        if not item.get("version") and component.get("cachedVersion"):
            item["resolvedVersion"] = component["cachedVersion"]
        components.append(item)
    return {**{k:v for k,v in doc.items() if k != "components"}, "components":components}

def component_summary(signature):
    return ", ".join(f"{c.get('uid','unknown')}={c.get('version') or c.get('resolvedVersion') or '?'}"
                     for c in signature.get("components",[])) or "(no components)"

def same_core_with_runtime_changes(old,new):
    # Reconcile only known native runtime components, not a game/loader upgrade.
    runtime = {"org.lwjgl","org.lwjgl3"}
    def core(doc):
        return {**doc,"components":[c for c in doc["components"] if c.get("uid") not in runtime]}
    return (any(c.get("uid")=="net.minecraft" and (c.get("version") or c.get("resolvedVersion")) for c in old["components"])
            and core(old)==core(new))

def reconcile_pack(base, target):
    expected, actual = pack_signature(base), pack_signature(target)
    if actual != expected and not same_core_with_runtime_changes(actual,expected):
        fail("Mounted Minecraft or loader components differ from P1. No worlds changed. "
             f"Base: {component_summary(expected)}; player: {component_summary(actual)}. "
             "Keep your old saves backed up and select a compatible P1 version.")
    path = target / "mmc-pack.json"
    raw = (base / "mmc-pack.json").read_bytes()
    old = path.read_bytes()
    if old != raw:
        backup = target / ".decksplit-backups"
        if backup.is_symlink():
            fail("Unsafe metadata backup directory")
        backup.mkdir(exist_ok=True)
        atomic(backup/f"mmc-pack-{time.time_ns()}.json",old)
        atomic(path,raw)
        print("Refreshed mounted Prism component metadata from P1; previous metadata backed up.",flush=True)

def validate_published_pack(root,cfg):
    base = instance_dir(root/"PrismLauncher",cfg["players"][0]["instance"])
    expected = pack_signature(base)
    if "pack_signature" in cfg:
        if cfg["pack_signature"] != expected:
            fail("P1 components changed since the last mod sync. Close PartyDeck and synchronize mods from P1.")
    elif cfg.get("pack_hash") != pack_hash(base):
        fail("Published metadata uses an older comparison. Close PartyDeck and synchronize mods from P1 once.")
    return base

def publish(root, cfg, confirm=True):
    require_closed(root)
    prism = root / "PrismLauncher"
    base = instance_dir(prism, cfg["players"][0]["instance"])
    mods = game_dir(base) / "mods"
    if not mods.is_dir():
        fail("Base must have a mods folder. Install Controlify first.")
    files = manifest(mods)
    if not any("controlify" in Path(p).name.lower() and p.lower().endswith(".jar") for p in files):
        fail("No enabled Controlify jar spotted in P1 mods; install Controlify before publishing.")
    pack = pack_hash(base)
    clones = []
    for p in cfg["players"][1:]:
        ident = p["instance"]
        if cfg.get("runtime_mode") == "partydeck-offline" and instance_absent(prism, ident):
            print(f"Legacy instance {ident} is absent; {p['name']} will use P1 unless their PartyDeck overlay still contains it.")
            continue
        clones.append(instance_dir(prism, ident))
    signature = pack_signature(base)
    for p in clones:
        actual = pack_signature(p)
        if actual != signature and not same_core_with_runtime_changes(actual,signature):
            fail(f"Legacy instance {p.name} has different Minecraft/loader components: {component_summary(actual)}. "
                 f"P1: {component_summary(signature)}. No worlds changed.")
    print(f"Publish {len(files)} mod files from P1; other instance mods become an exact mirror.")
    if confirm and not yes("Continue? Backups are retained"):
        return
    snapshots = root / "mod-snapshots"
    snapshots.mkdir(exist_ok=True)
    key = hashlib.sha256(json.dumps(files, sort_keys=True).encode()).hexdigest()
    snapshot = snapshots / key
    if not snapshot.exists():
        with tempfile.TemporaryDirectory(dir=snapshots, prefix=".stage-") as temp:
            path = Path(temp) / "mods"
            shutil.copytree(mods, path)
            if manifest(path) != files:
                fail("Base mods changed during sync")
            os.rename(path, snapshot)
    elif manifest(snapshot) != files:
        fail("Existing snapshot is corrupt")
    for p in [base] + clones:
        set_fullscreen(game_dir(p))
    for p in clones:
        reconcile_pack(base,p)
        sync_mods(snapshot, game_dir(p) / "mods")
    cfg.update(snapshot=key, pack_hash=pack, pack_signature=signature)
    write_json(root / "decksplit.json", cfg)
    print("Mod snapshot published. Mounted PartyDeck instances sync before each launch.")

def set_fullscreen(game):
    options = game / "options.txt"
    if options.is_symlink():
        fail("Unsafe options.txt link")
    data = options.read_text(errors="surrogateescape") if options.exists() else ""
    new, count = re.subn(r"(?m)^fullscreen:.*$", "fullscreen:true", data)
    if not count:
        new = (data.rstrip("\n") + "\n" if data else "") + "fullscreen:true\n"
    if new != data:
        atomic(options, new.encode(errors="surrogateescape"))

def partydeck_profile(game_root, environ=None):
    """Use the per-profile HOME documented by PartyDeck, not controller enumeration."""
    environ = os.environ if environ is None else environ
    # Expected sibling paths: <PartyDeck data>/tmp/game-N and profiles/NAME/home.
    data = game_root.parent.parent
    if game_root.parent.name != "tmp":
        fail("Automatic profiles require PartyDeck's mounted tmp/game-N layout.")
    home = Path(environ.get("HOME", ""))
    try:
        parts = home.relative_to(data / "profiles").parts
    except ValueError:
        fail("PartyDeck did not set a per-profile HOME. Enable unique per-profile environments.")
    if len(parts) != 2 or parts[1] != "home":
        fail("Unexpected PartyDeck profile HOME layout. Use a named PartyDeck profile.")
    name = parts[0]
    if not re.fullmatch(r"[A-Za-z0-9_]{3,16}", name):
        fail("PartyDeck profile name must be a valid Minecraft name (3–16 letters, numbers or underscores).")
    # Do not silently use the same persistent data for two unnamed guests.
    if name.lower() == "guest":
        fail("Create a named PartyDeck profile rather than selecting Guest.")
    return name

def enable_auto(root, cfg):
    require_closed(root)
    ident = validate_base(root / "PrismLauncher")
    if not cfg.get("players"):
        cfg["players"] = [{"name":"P1","profile":"","instance":ident}]
    if cfg["players"][0]["instance"] != ident:
        fail("Existing base instance does not match P1.")
    cfg["runtime_mode"] = "partydeck-offline"
    cfg.setdefault("server", "")
    publish(root, cfg, confirm=False)
    artifacts(root, cfg)

def choose_launch_account(prism, name=None, online=False):
    """Select an existing account; never mutate account records or authorization."""
    try:
        path = prism / "accounts.json"
        if path.is_symlink():
            fail("Unexpected accounts.json symlink; open Prism to repair accounts.")
        doc = json.loads(path.read_text())
        records = doc["accounts"]
        if doc.get("formatVersion") != 3 or not isinstance(records, list):
            fail("Unsupported Prism account format; update DeckSplit.")
    except (OSError, ValueError, KeyError, TypeError):
        fail("No readable Prism accounts in this instance. Sign in to the installed portable Prism in Desktop Mode.")
    accounts = []
    for record in records:
        if not isinstance(record, dict):
            continue
        profile = record.get("profile") or {}
        if not isinstance(profile, dict):
            continue
        ident, username = profile.get("id"), profile.get("name")
        if not isinstance(ident,str) or not re.fullmatch(r"[a-fA-F0-9]{32}|[a-fA-F0-9-]{36}", ident):
            continue
        if not isinstance(username,str) or not re.fullmatch(r"[A-Za-z0-9_]{3,16}", username):
            continue
        entitlement = record.get("entitlement") or {}
        eligible = record.get("type") == "MSA" and isinstance(entitlement,dict) and entitlement.get("ownsMinecraft") is True
        if eligible or record.get("type") == "Offline":
            accounts.append((username,ident,eligible,record.get("active") is True))
    owners = [a for a in accounts if a[2]]
    if not owners:
        fail("Prism has no eligible existing Minecraft account in this environment. Sign in through Prism first.")
    # Existing matching offline or online account is ideal; otherwise select
    # a real default account and pass the separate offline username.
    choices = owners if online else accounts
    matching = [a for a in choices if a[0] == name]
    if len(matching) > 1:
        fail("Duplicate Prism profile names; choose unique account names before launch.")
    chosen = matching[0] if matching else next((a for a in owners if a[3]),owners[0])
    if sum(a[0] == chosen[0] for a in accounts) != 1:
        fail("Duplicate Prism profile names; remove or rename duplicates in Prism.")
    return chosen[0], chosen[1]

def set_instance_account(instance, ident):
    # Prism's native per-instance account override uses the profile UUID.
    path = instance / "instance.cfg"
    if path.is_symlink():
        fail("Unsafe instance.cfg symlink")
    data = path.read_text(errors="surrogateescape")
    new = data
    for key,value in (("UseAccountForInstance","true"),("InstanceAccountId",ident)):
        new,n = re.subn(r"(?m)^"+key+r"=.*$",lambda _:key+"="+value,new)
        if not n:
            new = new.rstrip("\n")+"\n"+key+"="+value+"\n"
    if new != data:
        atomic(path,new.encode(errors="surrogateescape"))

def restore_libraries(canonical, mounted):
    """Restore missing cached jars into the writable overlay, not player files."""
    source = canonical / "libraries"
    dest = mounted / "libraries"
    if not source.is_dir():
        fail("The base Prism library cache is missing. Prepare and test P1 in Desktop Mode.")
    if source.is_symlink() or dest.is_symlink():
        fail("Unexpected library directory symlink; review the Prism portable installation.")
    count = 0
    for jar in source.rglob("*.jar"):
        rel = jar.relative_to(source)
        target = dest / rel
        if jar.is_symlink() or not jar.is_file() or not jar.resolve().is_relative_to(source.resolve()):
            continue
        if target.is_symlink() or not target.resolve().is_relative_to(dest.resolve()):
            fail("Unsafe mounted library path")
        if target.exists():
            if not target.is_file():
                fail("Mounted library path is not a file")
            continue
        if not jar.stat().st_size:
            continue
        # Stream to a temporary file, then install atomically; never remove a cache entry.
        target.parent.mkdir(parents=True,exist_ok=True)
        fd,tmp = tempfile.mkstemp(prefix=".decksplit-lib-",dir=target.parent)
        try:
            with os.fdopen(fd,"wb") as out, jar.open("rb") as src:
                shutil.copyfileobj(src,out)
            os.chmod(tmp,0o644)
            os.replace(tmp,target)
        finally:
            if os.path.exists(tmp): os.unlink(tmp)
        count += 1
    print(f"Restored {count} missing library jars from P1's cache.",flush=True)
    return count

def launch(root, game_root, profile=None, server=None):
    cfg = load(root)
    if not re.fullmatch(r"game-[0-3]", game_root.name):
        fail(f"Unknown PartyDeck runtime directory: {game_root}; expected game-0 through game-3")
    index = int(game_root.name[-1])
    auto = cfg.get("runtime_mode") == "partydeck-offline"
    if auto:
        if not os.path.ismount(game_root):
            fail("Automatic profiles require PartyDeck game mounting for save isolation.")
        name = partydeck_profile(game_root)
        # Preserve existing P2–P4 mappings by actual profile name, not slot.
        matches = [p for p in cfg["players"] if p["name"] == name]
        base = cfg["players"][0]["instance"]
        player = matches[0] if matches else {"name": name, "instance":base, "profile":""}
        if player["instance"] != base and instance_absent(game_root, player["instance"]):
            print(f"Legacy instance {player['instance']} is absent in this profile; using isolated P1 for {name}.", flush=True)
            player = {**player, "instance":base}
    else:
        if index >= len(cfg["players"]):
            fail("Unconfigured player slot")
        player = cfg["players"][index]
    instance = instance_dir(game_root, player["instance"])
    canonical = validate_published_pack(root,cfg)
    reconcile_pack(canonical,instance)
    snapshot = root / "mod-snapshots" / cfg["snapshot"]
    if not snapshot.is_dir():
        fail("Missing published mod snapshot")
    game = game_dir(instance)
    sync_mods(snapshot, game / "mods")
    set_fullscreen(game)
    argv = [str(game_root / cfg["prism_exe"]), "--launch", player["instance"]]
    account = profile if profile is not None else player["profile"]
    address = server if server is not None else cfg.get("server", "")
    if auto and profile is None:
        # Official Prism >=10 offline-name CLI. Prism still enforces account eligibility.
        selected, ident = choose_launch_account(game_root,name)
        set_instance_account(instance,ident)
        restore_libraries(root / "PrismLauncher",game_root)
        argv += ["--profile", selected, "--offline", name]
    elif account:
        argv += ["--profile", account]
    if address:
        if any(c.isspace() for c in address) or address.startswith("-"):
            fail("Invalid server address")
        argv += ["--server", address]
    print(f"Launching Minecraft slot {index + 1} ({player['name']})", flush=True)
    os.chdir(game_root)
    os.execv(argv[0], argv)

def artifacts(root, cfg):
    prism = root / "PrismLauncher"
    script = f"#!/usr/bin/env bash\nset -euo pipefail\ncd -- \"$(dirname -- \"$0\")\"\nexec python3 {shlex.quote(str(root / 'decksplit.py'))} --root {shlex.quote(str(root))} launch --game-root \"$PWD\" \"$@\"\n"
    atomic(prism / "launch.sh", script.encode(), 0o755)
    handler = dict(TEMPLATE)
    handler["info"] = ("Select named PartyDeck profiles and assign one controller to each. "
                       "On SteamOS use GamingModeLauncher.sh and disable Steam Input for the shortcut.")
    # Export-style blank path intentionally forces importer's explicit game-folder selection.
    p = root / "Minecraft-Splitscreen.pd2"
    with zipfile.ZipFile(p, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("handler.json", json.dumps(handler, indent=2))
    handler["path_gameroot"] = str(prism)
    write_json(root / "handler.local.json", handler)
    shortcut = root / "play.sh"
    gamemode = root / "PartyDeck" / "GamingModeLauncher.sh"
    atomic(shortcut, (f"#!/usr/bin/env bash\ncd -- {shlex.quote(str(gamemode.parent))}\nexec bash {shlex.quote(str(gamemode))} \"$@\"\n").encode(), 0o755)
    manage = root / "manage.sh"
    atomic(manage, (f"#!/usr/bin/env bash\nexec python3 {shlex.quote(str(root/'decksplit.py'))} --root {shlex.quote(str(root))} \"$@\"\n").encode(), 0o755)
    desktop = "[Desktop Entry]\nType=Application\nName=Minecraft Split-screen\nExec=\"" + str(shortcut).replace("\\","\\\\").replace('"','\\"') + "\"\nTerminal=false\nCategories=Game;\n"
    atomic(root / "Minecraft-Splitscreen.desktop", desktop.encode(), 0o755)

def register_handler(root, data=None):
    """Install a native v3 handler; preserve existing handler identity and save paths."""
    require_closed(root)
    if data is None:
        data = Path(os.environ.get("XDG_DATA_HOME") or Path.home()/".local/share") / "partydeck"
    handlers = data / "handlers"
    if handlers.is_symlink() or data.is_symlink():
        fail("Unexpected PartyDeck data symlink; use manual import.")
    target_root = str(root / "PrismLauncher")
    matches = []
    for path in handlers.glob("*/handler.json"):
        if path.is_symlink() or path.parent.is_symlink():
            continue
        try:
            item = json.loads(path.read_text())
        except (OSError, ValueError):
            continue
        game_root = item.get("path_gameroot")
        if isinstance(game_root, str) and game_root and os.path.normpath(game_root) == target_root and item.get("exec") == "launch.sh":
            matches.append((path,item))
    if len(matches) > 1:
        fail("Multiple existing DeckSplit handlers found. Use your original in PartyDeck; no handler changed.")
    if matches:
        path,item = matches[0]
        if item.get("spec_ver") != TEMPLATE["spec_ver"]:
            fail("Existing handler uses another specification version. No handler changed.")
        if item.get("overrides",{}).get("profile_unique_dirs") is not True:
            fail("Enable Unique per-profile environments on the existing handler first.")
        return path
    path = handlers / NAME / "handler.json"
    if path.parent.exists():
        fail("Handler folder already exists and does not match this installation; no files changed.")
    item = json.loads((root / "handler.local.json").read_text())
    path.parent.mkdir(parents=True, exist_ok=False)
    try:
        atomic(path, (json.dumps(item,indent=2)+"\n").encode(),0o644)
    except Exception:
        try: path.parent.rmdir()
        except OSError: pass
        raise
    return path

# Binary KeyValues (Steam shortcuts.vdf): fail on unsupported types, preserve entries and ordering.
def vdf_parse(data):
    pos = 0
    def take(n):
        nonlocal pos
        if pos+n > len(data): fail("Truncated Steam VDF")
        val = data[pos:pos+n]
        pos += n
        return val
    def string():
        nonlocal pos
        end = data.find(b"\0", pos)
        if end < 0: fail("Invalid Steam VDF string")
        val = data[pos:end]; pos = end+1
        return val
    def obj(depth=0):
        if depth > 64: fail("Too many VDF levels")
        values = []
        while True:
            kind = take(1)[0]
            if kind == 8: return values
            key = string()
            if kind == 0: value = obj(depth+1)
            elif kind == 1: value = string()
            elif kind in (2,3,4,6): value = take(4)
            elif kind == 7: value = take(8)
            else: fail(f"Unsupported VDF field type {kind}; no Steam file changed")
            values.append((kind,key,value))
    result = obj()
    if pos != len(data): fail("Unexpected VDF trailing data")
    return result

def vdf_dump(obj):
    out = bytearray()
    for kind,key,value in obj:
        out += bytes([kind]) + key + b"\0"
        if kind == 0: out += vdf_dump(value)
        elif kind == 1: out += value + b"\0"
        else: out += value
    return bytes(out) + b"\x08"

def steam_shortcut(root, account=None):
    if proc_names() & {"steam", "steamwebhelper"}:
        fail("Fully exit Steam from Desktop Mode, then rerun manage.sh shortcut.")
    steam = Path.home()/".local/share/Steam/userdata"
    if not steam.is_dir():
        steam = Path.home()/".steam/steam/userdata"
    choices = sorted(p for p in steam.glob("*/config") if p.parent.name.isdigit())
    if not choices: fail("No Steam user config found; add play.sh manually in Steam.")
    if account:
        choices = [p for p in choices if p.parent.name == account]
        if len(choices) != 1: fail("Unknown Steam user ID")
    if len(choices) > 1:
        print("Steam user IDs:", ", ".join(p.parent.name for p in choices))
        account = prompt("Steam user ID")
        return steam_shortcut(root, account)
    path = choices[0]/"shortcuts.vdf"
    existing = path.read_bytes() if path.exists() else vdf_dump([(0,b"shortcuts",[])])
    doc = vdf_parse(existing)
    if vdf_dump(doc) != existing or len(doc) != 1 or doc[0][:2] != (0,b"shortcuts"):
        fail("Unexpected Steam shortcut layout")
    entries = doc[0][2]
    exe = ('"' + str(root/"play.sh") + '"').encode()
    name = NAME.encode()
    for _, _, fields in entries:
        if not isinstance(fields,list): fail("Invalid shortcut entry")
        values = {k.lower(): v for _, k,v in fields}
        if values.get(b"exe") == exe and values.get(b"appname") == name:
            print("Steam shortcut already exists."); return
    keys = [int(k) for _,k,_ in entries if k.isdigit()]
    key = str(max(keys,default=-1)+1).encode()
    appid = zlib.crc32(exe+name) | 0x80000000
    fields = [(2,b"appid",struct.pack("<I",appid))]
    for k,v in {"AppName": NAME, "Exe":exe.decode(), "StartDir":'"'+str(root)+'"',
                "icon":"", "ShortcutPath":"", "LaunchOptions":"", "FlatpakAppID":""}.items():
        fields.append((1,k.encode(),v.encode()))
    for k,v in {"IsHidden":0,"AllowDesktopConfig":1,"AllowOverlay":1,
                "OpenVR":0,"Devkit":0,"DevkitOverrideAppID":0,"LastPlayTime":0}.items():
        fields.append((2,k.encode(),struct.pack("<I",v)))
    fields.append((0,b"tags",[]))
    entries.append((0,key,fields))
    if path.exists():
        atomic(path.with_name(f"shortcuts.vdf.decksplit-{time.time_ns()}.bak"), existing)
    if proc_names() & {"steam", "steamwebhelper"}:
        fail("Steam restarted; no shortcut written")
    if path.exists() and path.read_bytes() != existing:
        fail("Steam shortcuts changed during setup; retry with Steam closed")
    atomic(path,vdf_dump(doc))
    print("Steam shortcut added. Restart Steam. Disable Steam Input for this shortcut; ensure no forced Proton.")

def validate_base(prism):
    ident=base_id(prism)
    base=instance_dir(prism,ident)
    files=manifest(game_dir(base)/"mods")
    if not any("controlify" in Path(p).name.lower() and p.lower().endswith(".jar") for p in files):
        fail("Install Controlify in P1 before continuing.")
    pack_hash(base)
    return ident

def setup_players(root, cfg):
    require_closed(root)
    prism = root / "PrismLauncher"
    ident = validate_base(prism)
    names = [s.strip() for s in prompt("Player names (comma separated, 1 to 4)").split(",")]
    if not 1 <= len(names) <= 4 or any(not s for s in names) or len(set(names)) != len(names):
        fail("Enter 1 to 4 unique nonempty names")
    if any(any(ord(c)<32 for c in s) for s in names):
        fail("Invalid player name")
    targets = [f"P{i}" for i in range(2,len(names)+1)]
    if any((prism/"instances"/t).exists() for t in targets):
        fail("A P2/P3/P4 target is already present; do not overwrite existing player data.")
    profiles = [prompt(f"Prism account profile for {n} (exact account name)", n) for n in names]
    if len(set(profiles)) != len(profiles):
        fail("Each player needs a distinct legitimate Minecraft account/profile.")
    server = prompt("Optional multiplayer server host[:port], Enter for manual LAN joining")
    if server and (server.startswith("-") or any(c.isspace() for c in server)):
        fail("Invalid server")
    cfg.update(players=[{"name":n,"profile":p,"instance":i}
                        for n,p,i in zip(names,profiles,[ident]+targets)],server=server)
    created = []
    try:
        for target in targets:
            created.append(clone(prism,ident,target))
        publish(root,cfg,confirm=False)
    except Exception:
        # Only remove clones this run created, never an existing instance.
        if not (root/"decksplit.json").exists():
            for path in created:
                shutil.rmtree(path)
        raise
    artifacts(root,cfg)
    print(f"Created {len(names)} players. Handler: {root/'Minecraft-Splitscreen.pd2'}")

def add_player(root, name, profile):
    require_closed(root)
    cfg=load(root)
    if len(cfg["players"]) >= 4:
        fail("Maximum of four players supported.")
    name=name.strip()
    profile=profile.strip()
    if not name or not profile or any(ord(c)<32 for c in name+profile):
        fail("Enter a nonempty player name and exact Prism account profile.")
    if any(p["name"]==name or p["profile"]==profile for p in cfg["players"]):
        fail("That player name or account is already assigned.")
    prism=root/"PrismLauncher"
    base=validate_base(prism)
    if base != cfg["players"][0]["instance"]:
        fail("P1 does not match your existing setup.")
    target=f"P{len(cfg['players'])+1}"
    if (prism/"instances"/target).exists():
        fail(f"{target} already exists. No data has been changed.")
    path=clone(prism,base,target)
    cfg["players"].append({"name":name,"profile":profile,"instance":target})
    try:
        publish(root,cfg,confirm=False)
    except Exception:
        # Keep all old player directories; remove only this newly-created clone
        # if the new player wasn't committed to the mapping.
        if not any(p["instance"]==target for p in load(root)["players"]):
            shutil.rmtree(path)
        raise
    artifacts(root,cfg)
    return cfg

def find_existing_exe(directory, names):
    if not directory.is_dir() or directory.is_symlink():
        fail(f"Invalid managed application directory: {directory}")
    matches = [n for n in names if (directory/n).is_file() and os.access(directory/n,os.X_OK)]
    if len(matches) != 1:
        fail(f"Cannot safely identify application in {directory}. No files were replaced.")
    return matches[0]

def refresh_manager(root):
    source = Path(__file__).resolve()
    target = root/"decksplit.py"
    if source != target.resolve():
        atomic(target, source.read_bytes(), 0o755)
    gui = source.with_name("wizard.py")
    if gui.is_file() and gui.resolve() != (root/"wizard.py").resolve():
        atomic(root/"wizard.py",gui.read_bytes(),0o755)
    if (root/"wizard.py").is_file():
        shell = f"#!/usr/bin/env bash\nexec python3 {shlex.quote(str(root/'wizard.py'))} --root {shlex.quote(str(root))} \"$@\"\n"
        atomic(root/"Open DeckSplit.sh",shell.encode(),0o755)

def prepare_install(root, args):
    if platform.machine() not in ("x86_64","AMD64") or sys.platform != "linux":
        fail("Installer targets x86-64 Linux/SteamOS.")
    if os.geteuid() == 0: fail("Run as the normal desktop user, never root.")
    root.mkdir(parents=True,exist_ok=True)
    pending = root/"setup-pending.json"
    if (root/"decksplit.json").exists():
        fail("Setup already complete; open DeckSplit to manage it.")
    cfg = json.loads(pending.read_text()) if pending.exists() else {"versions":{}}
    # Recover previous partial installs only after explicit consent, never replace apps.
    if not pending.exists() and any((root/n).exists() for n in ("PrismLauncher","PartyDeck")):
        if not yes("Reuse the existing extracted applications and preserve their data?",True):
            raise KeyboardInterrupt
    with tempfile.TemporaryDirectory(dir=root,prefix=".downloads-") as temp:
        temp = Path(temp)
        for kind,folder,names in [
            ("prism","PrismLauncher",("PrismLauncher","prismlauncher")),
            ("partydeck","PartyDeck",("partydeck",)),
        ]:
            target=root/folder
            if target.exists():
                cfg[kind+"_exe"]=find_existing_exe(target,names)
                cfg["versions"].setdefault(kind,"existing")
                print(f"Reusing {target}",flush=True)
            else:
                local=getattr(args,kind+"_archive",None)
                tag=getattr(args,kind+"_tag",None)
                archive,version=(Path(local).expanduser().resolve(),"local") if local else download(kind,temp,tag)
                cfg[kind+"_exe"]=extract(archive,target,set(names))
                cfg["versions"][kind]=version
            write_json(pending,cfg)
    if not (root/"PartyDeck"/"GamingModeLauncher.sh").is_file():
        fail("Missing GamingModeLauncher.sh in SteamOS release")
    refresh_manager(root)
    artifacts(root,cfg)
    return cfg

def install(root, args):
    if (root/"decksplit.json").exists():
        print(f"Already configured. Run {root/'manage.sh'} status, sync, or launch the graphical manager.")
        return
    cfg=prepare_install(root,args)
    try:
        base_id(root/"PrismLauncher")
    except (RuntimeError,OSError):
        print("Create P1 in Prism, install Controlify, run it once, then close Minecraft and Prism.",flush=True)
        result=subprocess.run([str(root/"PrismLauncher"/cfg["prism_exe"])],cwd=root/"PrismLauncher")
        if result.returncode:
            print(f"Prism returned status {result.returncode}; setup remains resumable.")
    setup_players(root,cfg)
    (root/"setup-pending.json").unlink(missing_ok=True)
    finish(root)

def finish(root):
    print(f"Import {root/'Minecraft-Splitscreen.pd2'} in PartyDeck; choose {root/'PrismLauncher'} as game root if prompted.")
    print("Create one PartyDeck profile per player, add to matching slots in order, and assign controllers.")
    if yes("Open PartyDeck in Desktop Mode now",True):
        cfg=load(root)
        subprocess.Popen([str(root/"PartyDeck"/cfg["partydeck_exe"])],cwd=root/"PartyDeck",stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    print("To add the Steam shortcut: fully exit Steam in Desktop Mode, then run:")
    print(shlex.quote(str(root/"manage.sh"))+" shortcut")
    if yes("Add Steam shortcut now",True):
        if proc_names() & {"steam","steamwebhelper"}:
            input("Exit Steam completely using Steam > Exit in Desktop Mode, then press Enter... ")
        try:
            steam_shortcut(root)
        except RuntimeError as error:
            print(f"Shortcut not added: {error}")
    print("Disable Steam Input for the new shortcut and do not force Proton. Manual shortcut alternative: add play.sh as a non-Steam game.")

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root",type=Path,default=DEFAULT_ROOT)
    sub = parser.add_subparsers(dest="cmd",required=True)
    p=sub.add_parser("install")
    p.add_argument("--root",dest="install_root",type=Path)
    p.add_argument("--prism-archive")
    p.add_argument("--partydeck-archive")
    p.add_argument("--prism-tag")
    p.add_argument("--partydeck-tag")
    sub.add_parser("resume")
    sub.add_parser("sync",aliases=["update"])
    s=sub.add_parser("shortcut"); s.add_argument("--account")
    l=sub.add_parser("launch"); l.add_argument("--game-root",type=Path,required=True)
    l.add_argument("--profile"); l.add_argument("--server")
    c=sub.add_parser("server"); c.add_argument("address",nargs="?",default="")
    a=sub.add_parser("profile"); a.add_argument("slot",type=int,choices=range(1,5)); a.add_argument("account")
    add=sub.add_parser("add-player"); add.add_argument("name"); add.add_argument("profile")
    sub.add_parser("status")
    args=parser.parse_args()
    root=(getattr(args,"install_root",None) or args.root).expanduser().resolve()
    if args.cmd=="install": install(root,args)
    elif args.cmd=="resume":
        cfg=json.loads((root/"setup-pending.json").read_text())
        if (root/"decksplit.json").exists(): fail("Setup already complete")
        setup_players(root,cfg)
        (root/"setup-pending.json").unlink(missing_ok=True)
        finish(root)
    elif args.cmd in ("sync","update"): publish(root,load(root))
    elif args.cmd=="shortcut": steam_shortcut(root,args.account)
    elif args.cmd=="launch":
        try:
            launch(root,args.game_root,args.profile,args.server)
        except (RuntimeError,OSError,ValueError) as err:
            log = root / "launch-error.log"
            with log.open("a", encoding="utf-8") as file:
                file.write(f"{args.game_root.name}: {err}\n")
            raise
    elif args.cmd=="server":
        if args.address.startswith("-") or any(c.isspace() for c in args.address): fail("Invalid server")
        cfg=load(root); cfg["server"]=args.address; write_json(root/"decksplit.json",cfg)
    elif args.cmd=="profile":
        cfg=load(root)
        if args.slot > len(cfg["players"]): fail("Unconfigured slot")
        if not args.account.strip(): fail("Enter a Prism account profile name")
        if any(p["profile"]==args.account for i,p in enumerate(cfg["players"]) if i!=args.slot-1):
            fail("Account already mapped to another player")
        cfg["players"][args.slot-1]["profile"]=args.account
        write_json(root/"decksplit.json",cfg)
    elif args.cmd=="add-player": add_player(root,args.name,args.profile)
    elif args.cmd=="status": print(json.dumps(load(root),indent=2))

if __name__=="__main__":
    try: main()
    except (RuntimeError, OSError, ValueError, tarfile.TarError, subprocess.SubprocessError) as error:
        print(f"DeckSplit: {error}",file=sys.stderr); sys.exit(1)
    except KeyboardInterrupt:
        print("\nCancelled.",file=sys.stderr); sys.exit(130)
