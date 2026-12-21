#!/usr/bin/env python3
"""Persistent per-modpack/per-player instances; PartyDeck only isolates input/display."""
import argparse, contextlib, fcntl, filecmp, hashlib, json, os, re, shlex, shutil, subprocess, sys, tempfile, time, zipfile, zlib
from pathlib import Path
from types import SimpleNamespace
import decksplit as d

VERSION = "0.4.3"
CONTROLIFY_DEFAULTS = {"generic":{"guide":{"ingame_gui_scale":2,"screen_gui_scale":2}}}
CONTROLIFY_FILE = "default_controlify_profile.json"
def state(root):
    return json.loads((root/"decksplit-v4.json").read_text())
def save(root, cfg):
    d.write_json(root/"decksplit-v4.json", cfg)
def key(*parts):
    return hashlib.sha256("\0".join(parts).encode()).hexdigest()[:20]
def prism(root):
    return root/"PrismLauncher"
def settings(path, values):
    if path.is_symlink(): d.fail(f"Unsafe settings link: {path}")
    raw=path.read_text(errors="surrogateescape") if path.exists() else ""
    for k,v in values.items():
        if "\n" in str(v) or "\r" in str(v): d.fail("Invalid settings value")
        raw,n=re.subn(r"(?m)^"+re.escape(k)+r"=.*$",lambda _:f"{k}={v}",raw)
        if not n:
            lines=raw.splitlines(keepends=True)
            section=next((i for i,line in enumerate(lines) if line.strip()=="[General]"),None)
            if section is None:
                index=next((i for i,line in enumerate(lines) if line.startswith("[")),len(lines))
            else:
                index=next((i for i in range(section+1,len(lines)) if lines[i].startswith("[")),len(lines))
            if index and not lines[index-1].endswith("\n"): lines[index-1]+="\n"
            lines.insert(index,f"{k}={v}\n")
            raw="".join(lines)
    d.atomic(path,raw.encode(errors="surrogateescape"))
@contextlib.contextmanager
def lock(path, nonblock=False):
    path.parent.mkdir(parents=True,exist_ok=True)
    with path.open("a") as f:
        try: fcntl.flock(f,fcntl.LOCK_EX|(fcntl.LOCK_NB if nonblock else 0))
        except BlockingIOError: d.fail("This player is already running. Close that game first.")
        yield
def cfg_lock(root):
    return lock(root/"v4-locks"/"config.lock")
def initialize(root, args=None):
    root.mkdir(parents=True,exist_ok=True)
    args=args or SimpleNamespace()
    if not (root/"decksplit-v4.json").exists():
        d.require_closed(root)
        if not all((root/p).is_dir() for p in ("PrismLauncher","PartyDeck")):
            if (root/"decksplit.json").exists(): d.fail("Existing installation is incomplete; repair it before upgrading.")
            if sys.platform!="linux" or os.uname().machine!="x86_64" or os.geteuid()==0:
                d.fail("Run on x86-64 Linux as a normal desktop user.")
            with tempfile.TemporaryDirectory(dir=root,prefix=".downloads-v4-") as temp:
                for kind,folder,names in (("prism","PrismLauncher",("PrismLauncher","prismlauncher")),("partydeck","PartyDeck",("partydeck",))):
                    if (root/folder).exists():
                        d.find_existing_exe(root/folder,names)
                        continue
                    local=getattr(args,kind+"_archive",None)
                    tag=getattr(args,kind+"_tag",None)
                    archive,version=(Path(local).expanduser().resolve(),"local") if local else d.download(kind,Path(temp),tag)
                    d.extract(archive,root/folder,set(names))
        with cfg_lock(root):
            cfg={"schema":4,"packs":{},"prism_exe":d.find_existing_exe(prism(root),("PrismLauncher","prismlauncher")),
                 "partydeck_exe":d.find_existing_exe(root/"PartyDeck",("partydeck",))}
            if not (root/"PartyDeck"/"GamingModeLauncher.sh").is_file(): d.fail("Missing PartyDeck GamingModeLauncher.sh")
            save(root,cfg)
    code=root/"v4"
    if Path(__file__).resolve()!= (code/"decksplit4.py").resolve():
        d.require_closed(root)
    for name in ("decksplit.py","wizard.py","decksplit4.py","wizard4.py","serverpack.py","generate-server-files.sh","deploy-server.local.sh.example"):
        src=Path(__file__).with_name(name)
        dst=code/name
        if src.resolve()!=dst.resolve(): d.atomic(dst,src.read_bytes(),0o755)
    for name in ("generate-server-files.sh","deploy-server.local.sh.example"):
        target=root/name
        # The generator is managed code; never replace the user's private deployment wrapper.
        if name=="generate-server-files.sh" or not target.exists():
            d.atomic(target,(code/name).read_bytes(),0o755)
    with cfg_lock(root):
        overrides=root/CONTROLIFY_FILE
        if not overrides.exists() and not overrides.is_symlink(): d.write_json(overrides,CONTROLIFY_DEFAULTS)
    launcher=f"#!/usr/bin/env bash\nexec python3 {shlex.quote(str(code/'wizard4.py'))} --root {shlex.quote(str(root))} \"$@\"\n"
    d.atomic(root/"Open DeckSplit v4.sh",launcher.encode(),0o755)
    if not (root/"play.sh").exists():
        game=root/"PartyDeck"/"GamingModeLauncher.sh"
        d.atomic(root/"play.sh",f"#!/usr/bin/env bash\ncd {shlex.quote(str(game.parent))}\nexec bash {shlex.quote(str(game))} \"$@\"\n".encode(),0o755)
    return state(root)
def bases(root,cfg):
    excluded={p["id"] for pack in cfg["packs"].values() for p in pack["players"].values()}
    p=prism(root)/"instances"
    return [(x.name,d.get_name(x) or x.name) for x in sorted(p.iterdir()) if x.is_dir() and not x.is_symlink() and (x/"instance.cfg").is_file() and x.name not in excluded and not x.name.startswith("decksplit-")] if p.is_dir() else []
def has_controlify(instance):
    """Recognize enabled, top-level mod JARs by the actual mod ID, not filename."""
    mods=d.game_dir(instance)/"mods"
    if not mods.is_dir() or mods.is_symlink(): return False
    try: jars=list(mods.iterdir())
    except OSError: return False
    for jar in jars:
        if jar.is_symlink() or not jar.is_file() or jar.suffix.lower()!=".jar": continue
        try:
            with zipfile.ZipFile(jar) as archive:
                def metadata(name):
                    try: info=archive.getinfo(name)
                    except KeyError: return None
                    if info.file_size>1024*1024: return None
                    return archive.read(info).decode("utf-8-sig")
                for name in ("fabric.mod.json","quilt.mod.json"):
                    raw=metadata(name)
                    if raw is None: continue
                    try:
                        doc=json.loads(raw)
                        if name=="quilt.mod.json": doc=doc.get("quilt_loader",{})
                        if isinstance(doc,dict) and doc.get("id")=="controlify": return True
                    except (ValueError,AttributeError): continue
                for name in ("META-INF/neoforge.mods.toml","META-INF/mods.toml"):
                    raw=metadata(name)
                    if raw is None: continue
                    if re.search(r"""(?ms)^\s*\[\[mods\]\]\s*$(?:(?!^\s*\[).)*?^\s*modId\s*=\s*['"]controlify['"]\s*(?:#.*)?$""",raw): return True
                    if re.search(r"""(?m)^\s*mods\s*=\s*\[[^\]]*?\{\s*modId\s*=\s*['"]controlify['"]""",raw): return True
        except (OSError,ValueError,RuntimeError,zipfile.BadZipFile,NotImplementedError,zlib.error): continue
    return False
def recommend_controlify(instance):
    return f"{d.get_name(instance) or instance.name}: Controlify not detected. Install or enable Controlify in Prism for controller support. Launch can continue."
def warning(root,message,notify=False):
    print("DeckSplit warning: "+message,file=sys.stderr,flush=True)
    try:
        log=root/"v4-logs"/"warnings.log"
        log.parent.mkdir(exist_ok=True)
        with log.open("a") as f: f.write(time.strftime("%Y-%m-%d %H:%M:%S")+" "+message+"\n")
    except OSError: pass
    if notify and os.environ.get("DBUS_SESSION_BUS_ADDRESS") and shutil.which("notify-send"):
        try: subprocess.run(["notify-send","-t","7000","DeckSplit",message],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,timeout=2,check=False)
        except (OSError,subprocess.SubprocessError): pass
def validate_base(root,base_id):
    base=d.instance_dir(prism(root),base_id)
    d.game_dir(base)
    d.pack_signature(base)
    return base
def deep_merge(original,overrides):
    """JSON object merge; scalar/list values in the override replace just that key."""
    result=dict(original)
    for k,value in overrides.items():
        if isinstance(value,dict):
            result[k]=deep_merge(result.get(k,{}) if isinstance(result.get(k),dict) else {},value)
        else: result[k]=value
    return result
def apply_controlify_overrides(root,instance):
    """Only modify actual versioned profiles; never invent a profile/schema."""
    source=root/CONTROLIFY_FILE
    if not source.exists() and not source.is_symlink(): return 0
    try:
        if source.is_symlink(): raise ValueError("override file is a symlink")
        overrides=json.loads(source.read_text())
        if not isinstance(overrides,dict): raise ValueError("expected a JSON object")
        if "schema_version" in overrides: raise ValueError("schema_version must not be overridden")
    except (OSError,ValueError,RecursionError) as e:
        warning(root,f"Skipping Controlify overrides: {e}")
        return 0
    if not overrides: return 0
    game=d.game_dir(instance)
    directory=game/"config"/"controlify"
    if (game/"config").is_symlink() or directory.is_symlink():
        warning(root,f"{d.get_name(instance)}: unsafe Controlify config link; overrides skipped.")
        return 0
    profiles=sorted(p for p in directory.glob("profile-*.json") if re.fullmatch(r"profile-[0-9]+\.json",p.name))
    if not profiles:
        warning(root,f"{d.get_name(instance)}: no Controlify profile JSON yet; overrides will be tried next launch.")
        return 0
    changed=0
    for p in profiles:
        try:
            if p.is_symlink(): raise ValueError("profile is a symlink")
            raw=p.read_bytes()
            doc=json.loads(raw)
            if not isinstance(doc,dict) or type(doc.get("schema_version")) is not int:
                raise ValueError("unrecognized Controlify profile format")
            # Avoid injecting the modern guide schema into an unrelated/older profile format.
            if isinstance(overrides.get("generic"),dict) and "guide" in overrides["generic"]:
                if not isinstance(doc.get("generic"),dict) or not isinstance(doc["generic"].get("guide"),dict):
                    raise ValueError("profile does not contain generic.guide")
            merged=deep_merge(doc,overrides)
            if merged==doc: continue
            backup=instance/".decksplit-backups"
            if backup.is_symlink(): raise ValueError("unsafe backup directory")
            backup=backup/"controlify"
            if backup.is_symlink(): raise ValueError("unsafe backup directory")
            d.atomic(backup/f"{p.stem}-{time.time_ns()}.json",raw)
            d.write_json(p,merged)
            changed+=1
        except (OSError,ValueError,TypeError,RecursionError) as e:
            warning(root,f"{d.get_name(instance)}: skipping Controlify {p.name}: {e}")
    return changed
def handler(root,pack, data=None):
    stub=root/"v4-handlers"/pack["key"]
    stub.mkdir(parents=True,exist_ok=True)
    cmd=f"#!/usr/bin/env bash\nset -euo pipefail\ncd -- \"$(dirname -- \"$0\")\"\nexec python3 {shlex.quote(str(root/'v4/decksplit4.py'))} --root {shlex.quote(str(root))} launch --base {shlex.quote(pack['base'])} --game-root \"$PWD\" \"$@\"\n"
    d.atomic(stub/"launch.sh",cmd.encode(),0o755)
    data=data or Path(os.environ.get("XDG_DATA_HOME") or Path.home()/".local/share")/"partydeck"
    if data.is_symlink() or (data/"handlers").is_symlink(): d.fail("Unsafe PartyDeck directory")
    path=data/"handlers"/pack["handler"]/"handler.json"
    if path.parent.is_symlink() or path.is_symlink(): d.fail("Unsafe handler path")
    item={**d.TEMPLATE,"name":pack["handler"],"version":VERSION,"path_gameroot":str(stub),
          "info":"Choose named PartyDeck profiles and assign controllers. Persistent Prism instances are generated automatically."}
    if path.exists():
        old=json.loads(path.read_text())
        if old.get("path_gameroot")!=str(stub) or old.get("exec")!="launch.sh" or old.get("spec_ver")!=3:
            d.fail("Handler name collision: existing handler left untouched.")
        item={**old,"version":VERSION,"info":item["info"],"overrides":{**old.get("overrides",{}),"profile_unique_dirs":True}}
    elif path.parent.exists():
        d.fail("Existing handler folder has no handler.json; not replacing.")
    d.atomic(path,(json.dumps(item,indent=2)+"\n").encode(),0o644)
    return path
def enable(root,base_id,server="",data=None):
    d.require_closed(root)
    with cfg_lock(root):
        cfg=state(root)
        base=validate_base(root,base_id)
        configure_fullscreen(base)
        configure_all_fullscreen(root)
        if not has_controlify(base): warning(root,recommend_controlify(base))
        if base_id not in {i for i,n in bases(root,cfg)}: d.fail("Choose a base modpack, not a generated player instance.")
        name=d.get_name(base) or base_id
        pack=cfg["packs"].get(base_id)
        if pack is None:
            code=key(str(root),base_id)
            safe=re.sub(r'[^A-Za-z0-9 ._-]','_',name).strip(" .")[:60] or "Minecraft"
            pack={"key":code,"base":base_id,"name":name,"handler":f"{safe} - DeckSplit {code[:6]}","players":{}}
        check_server(server)
        pack.update(name=name,server=server)
        cfg["packs"][base_id]=pack
        # Persist intent before creating the external handler, so retry repairs it.
        save(root,cfg)
        return handler(root,pack,data)
def check_server(server):
    if server and (server.startswith("-") or any(c.isspace() for c in server)): d.fail("Invalid server address")
def player_id(base,name): return "decksplit-"+key(base,name)
def ensure_player(root,pack,name):
    base=d.instance_dir(prism(root),pack["base"])
    entry=pack["players"].get(name)
    ident=player_id(pack["base"],name)
    dest=prism(root)/"instances"/ident
    if entry is None:
        if dest.exists() or dest.is_symlink():
            d.fail(f"Unregistered instance {ident} already exists. No data replaced; rename or back it up before retrying.")
        display=f"{d.get_name(base)} - {name}"
        if any(n==display for i,n in bases(root,{"packs":{}})): d.fail(f"An unmanaged instance named {display} already exists. Rename it before creating this player.")
        dest=d.clone(prism(root),pack["base"],ident)
        settings(dest/"instance.cfg",{"name":display})
        snapshot=d.manifest(d.game_dir(dest)/"mods")
        entry={"id":ident,"mode":"inherit","last":snapshot,"overrides":{}}
        pack["players"][name]=entry
    else:
        if entry["id"]!=ident: d.fail("Invalid generated instance mapping")
        dest=d.instance_dir(prism(root),ident)
    return entry,dest
def synchronize(root, pack, entry, dest):
    if entry["mode"]=="independent": return
    base=d.instance_dir(prism(root),pack["base"])
    if not d.same_core_with_runtime_changes(d.pack_signature(dest),d.pack_signature(base)) and d.pack_signature(dest)!=d.pack_signature(base):
        d.fail("Minecraft/loader components changed. Back up your worlds and update the player instance in Prism, or switch it to Independent mode. No automatic world upgrade.")
    # Mod-only inheritance. No player saves, configs, options or component files overwritten.
    src=d.game_dir(base)/"mods"; target=d.game_dir(dest)/"mods"
    current=d.manifest(target); upstream=d.manifest(src); previous=entry["last"]
    overrides=dict(entry["overrides"])
    for f in set(current)|set(previous):
        if current.get(f)==previous.get(f): continue
        if f in current: overrides[f]="local"
        elif f in upstream or f in previous: overrides[f]="exclude"
        else: overrides.pop(f,None)
    desired={f:h for f,h in upstream.items() if f not in overrides}
    desired.update({f:h for f,h in current.items() if overrides.get(f)=="local"})
    if desired!=current:
        # Stage a complete new mods directory. Keep the old contents as a recoverable backup.
        backup=dest/".decksplit-backups"
        if backup.is_symlink(): d.fail("Unsafe backup directory")
        backup.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=target.parent,prefix=".decksplit-mods-") as temp:
            stage=Path(temp)/"mods"; stage.mkdir()
            for f in desired:
                p=stage/f; p.parent.mkdir(parents=True,exist_ok=True)
                shutil.copy2((target if overrides.get(f)=="local" else src)/f,p)
            if d.manifest(stage)!=desired: d.fail("Mods changed during synchronization. Close Prism and retry.")
            old=backup/f"mods-{time.time_ns()}"
            if target.exists(): target.rename(old)
            try: stage.rename(target)
            except Exception:
                if old.exists(): old.rename(target)
                raise
    entry["last"]=desired; entry["overrides"]=overrides
def runtime_conflict(source,target):
    for item in sorted(target.iterdir()):
        dest=source/item.name
        if not dest.exists() and not dest.is_symlink(): continue
        if item.is_symlink() and dest.is_symlink():
            if os.readlink(item)!=os.readlink(dest): return item
            continue
        if item.is_dir() and dest.is_dir() and not item.is_symlink() and not dest.is_symlink():
            conflict=runtime_conflict(dest,item)
            if conflict is not None: return conflict
            continue
        if item.is_file() and dest.is_file() and not item.is_symlink() and not dest.is_symlink() and filecmp.cmp(item,dest,shallow=False):
            continue
        return item
    return None
def merge_runtime_directory(source,target):
    for item in sorted(target.iterdir()):
        dest=source/item.name
        if not dest.exists() and not dest.is_symlink(): item.rename(dest); continue
        if item.is_dir() and not item.is_symlink(): merge_runtime_directory(dest,item)
        else: item.unlink()
    target.rmdir()
def runtime(root,pack,entry,dest):
    canonical=prism(root)
    r=root/"v4-runtime"/pack["key"]/entry["id"]
    r.mkdir(parents=True,exist_ok=True)
    # Large already-downloaded assets and runtimes stay shared; metadata/config/accounts are private.
    for name in ("libraries","assets","java"):
        source=canonical/name
        target=r/name
        if source.is_symlink(): d.fail(f"Unexpected runtime source {source}")
        if target.is_symlink():
            if target.resolve()!=source.resolve(): d.fail(f"Unexpected runtime link {target}")
            continue
        if target.exists():
            if not target.is_dir(): d.fail(f"Unexpected runtime directory {target}")
            if not source.exists(): target.rename(source)
            else:
                conflict=runtime_conflict(source,target)
                if conflict is not None: d.fail(f"Unexpected runtime directory {target} conflicts at {conflict.relative_to(target)}; no files replaced.")
                merge_runtime_directory(source,target)
        if not source.exists(): source.mkdir(parents=True)
        target.symlink_to(source,target_is_directory=True)
    for name in ("meta","icons"):
        source=canonical/name
        if source.is_dir(): shutil.copytree(source,r/name,dirs_exist_ok=True)
    for name in ("accounts.json","prismlauncher.cfg"):
        source=canonical/name
        if source.is_file() and not source.is_symlink(): d.atomic(r/name,source.read_bytes())
    # Explicit directory is supported by Prism; actual clones are normal canonical instances.
    settings(r/"prismlauncher.cfg",{"InstanceDir":str(canonical/"instances"),"QuitAfterGameStop":"true","CloseAfterLaunch":"false"})
    return r
def desktop_prism_closed(root):
    # Other DeckSplit runtimes are expected; do not mistake them for the canonical editor.
    r=os.fsencode(str(root/"v4-runtime"))+b"/"
    for p,n in d.live_processes():
        if n=="prismlauncher":
            try: args=(p/"cmdline").read_bytes().split(b"\0")
            except OSError: continue
            if not any(a.startswith(r) for a in args): d.fail("Close the desktop Prism Launcher before starting split-screen.")
def configure_all_fullscreen(root):
    """Apply the default fullscreen options to every safe instance directory."""
    instances=prism(root)/"instances"
    if not instances.is_dir() or instances.is_symlink(): return []
    updated=[]
    for instance in sorted(instances.iterdir()):
        if instance.name.startswith(".") or instance.is_symlink() or not instance.is_dir(): continue
        if not (instance/"instance.cfg").is_file(): continue
        try:
            configure_fullscreen(instance)
            updated.append(instance.name)
        except (RuntimeError,OSError,ValueError,KeyError): continue
    return updated
def configure_fullscreen(instance):
    """Minecraft 26.1+ separates borderless from exclusive fullscreen."""
    game=d.game_dir(instance)
    options=game/"options.txt"
    components=d.pack_document(instance)["components"]
    version=next((c.get("version") or c.get("cachedVersion") or "" for c in components if c.get("uid")=="net.minecraft"),"")
    # Old Minecraft only has the fullscreen flag. New calendar-versioned
    # releases support the exclusiveFullscreen option (26.1-pre-2 onward).
    modern=bool(re.match(r"^(?:2[6-9]|[3-9][0-9])\.",str(version)))
    mode=os.environ.get("DECKSPLIT_FULLSCREEN_MODE","exclusive").lower()
    if mode not in ("exclusive","borderless"): d.fail("DECKSPLIT_FULLSCREEN_MODE must be exclusive or borderless")
    d.set_fullscreen(game)
    if modern:
        raw=options.read_text(errors="surrogateescape")
        value="exclusiveFullscreen:"+("true" if mode=="exclusive" else "false")
        new,n=re.subn(r"(?m)^exclusiveFullscreen:.*$",value,raw)
        if not n: new=raw.rstrip("\n")+"\n"+value+"\n"
        if new!=raw: d.atomic(options,new.encode(errors="surrogateescape"))
    return f"fullscreen:true"+(f", exclusiveFullscreen:{str(mode=='exclusive').lower()}" if modern else "")
def match_slot_size(instance):
    """Optional window-size fallback: only query the inherited nested X display."""
    if os.environ.get("DECKSPLIT_MATCH_SLOT_SIZE")!="1" or not os.environ.get("DISPLAY"): return
    try:
        result=subprocess.run(["xrandr","--current"],capture_output=True,text=True,timeout=3,check=True)
        match=re.search(r"\bcurrent\s+(\d+)\s+x\s+(\d+)",result.stdout)
        if not match: return
        w,h=map(int,match.groups())
        if not (320<=w<=16384 and 200<=h<=16384): return
    except (OSError,subprocess.SubprocessError): return
    settings(instance/"instance.cfg",{"OverrideWindow":"true","LaunchMaximized":"false","MinecraftWinWidth":str(w),"MinecraftWinHeight":str(h)})
def launch(root,base_id,game_root,profile=None,server=None):
    if not re.fullmatch(r"game-[0-3]",game_root.name): d.fail("Launch from a PartyDeck slot.")
    name=d.partydeck_profile(game_root)
    ident=player_id(base_id,name)
    with lock(root/"v4-locks"/(ident+".lock"),True):
        desktop_prism_closed(root)
        with cfg_lock(root):
            cfg=state(root); pack=cfg["packs"].get(base_id)
            if not pack: d.fail("Modpack is not enabled. Open DeckSplit Manager.")
            existing=prism(root)/"instances"/ident
            for proc,n in d.live_processes():
                if n not in ("java","javaw"): continue
                try:
                    cmd=(proc/"cmdline").read_bytes()
                    cwd=os.readlink(proc/"cwd")
                except OSError: continue
                if os.fsencode(str(existing)+"/") in cmd or cwd==str(existing) or cwd.startswith(str(existing)+"/"):
                    d.fail("This player instance is already running outside DeckSplit.")
            entry,dest=ensure_player(root,pack,name)
            save(root,cfg)
            synchronize(root,pack,entry,dest)
            save(root,cfg)
            if has_controlify(dest):
                updated=apply_controlify_overrides(root,dest)
                if updated: print(f"DeckSplit: {name}: updated {updated} Controlify profile(s)",flush=True)
            else: warning(root,recommend_controlify(dest),notify=True)
            selected,aid=d.choose_launch_account(prism(root),profile or name)
            if profile and selected!=profile: d.fail("Requested Prism account was not found.")
            d.set_instance_account(dest,aid)
            configure_all_fullscreen(root)
            fullscreen=configure_fullscreen(dest)
            match_slot_size(dest)
            print(f"DeckSplit: {name} startup display options: {fullscreen}",flush=True)
            r=runtime(root,pack,entry,dest)
            address=pack.get("server","") if server is None else server
            check_server(address)
            argv=[str(prism(root)/cfg["prism_exe"]),"--dir",str(r),"--launch",entry["id"],"--profile",selected,"--offline",name]
            if address: argv+=["--server",address]
        # Preserve PartyDeck environment, including HOME, input isolation and display.
        print(f"DeckSplit {VERSION}: launching {pack['name']} — {name}",flush=True)
        return subprocess.call(argv,cwd=r)
def set_mode(root,base,name,mode):
    d.require_closed(root)
    with cfg_lock(root):
        cfg=state(root); entry=cfg["packs"][base]["players"][name]
        if mode not in ("inherit","independent"): d.fail("Invalid mode")
        entry["mode"]=mode
        save(root,cfg)
def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("--root",type=Path,default=d.DEFAULT_ROOT)
    sub=parser.add_subparsers(dest="cmd",required=True)
    p=sub.add_parser("launch"); p.add_argument("--base",required=True); p.add_argument("--game-root",type=Path,required=True); p.add_argument("--profile"); p.add_argument("--server")
    p=sub.add_parser("enable"); p.add_argument("base"); p.add_argument("--server",default="")
    sub.add_parser("list")
    p=sub.add_parser("mode"); p.add_argument("base"); p.add_argument("player"); p.add_argument("mode",choices=["inherit","independent"])
    p=sub.add_parser("shortcut"); p.add_argument("--account")
    args=parser.parse_args(); root=args.root.expanduser().resolve()
    try:
        if args.cmd=="launch": return launch(root,args.base,args.game_root,args.profile,args.server)
        if args.cmd=="enable": print(enable(root,args.base,args.server))
        if args.cmd=="list":
            cfg=state(root)
            for i,n in bases(root,cfg): print(i,n,"(enabled)" if i in cfg["packs"] else "")
        if args.cmd=="mode": set_mode(root,args.base,args.player,args.mode)
        if args.cmd=="shortcut": d.steam_shortcut(root,args.account)
        return 0
    except (RuntimeError,OSError,ValueError,KeyError) as e:
        print("DeckSplit:",e,file=sys.stderr,flush=True)
        if args.cmd=="launch":
            try:
                logs=root/"v4-logs"; logs.mkdir(exist_ok=True)
                with (logs/"launch-errors.log").open("a") as f: f.write(time.strftime("%Y-%m-%d %H:%M:%S")+" "+str(e)+"\n")
            except OSError: pass
        return 1
if __name__=="__main__": sys.exit(main())
