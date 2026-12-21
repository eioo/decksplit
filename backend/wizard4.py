#!/usr/bin/env python3
"""Graphical setup and management."""
import argparse, os, shutil, subprocess, sys
from pathlib import Path
import decksplit as d
import decksplit4 as v
from wizard import Dialog, Cancelled

def open_prism(root,cfg):
    d.require_closed(root)
    p=root/"PrismLauncher"
    subprocess.run([str(p/cfg["prism_exe"])],cwd=p)
def select_pack(root,cfg,ui,enabled=False):
    items=v.bases(root,cfg)
    if enabled: items=[(i,n) for i,n in items if i in cfg["packs"]]
    if not items:
        ui.info("No eligible modpacks found. Open Prism, install a modpack with Controlify, then start and close Minecraft.")
        raise Cancelled
    return ui.choose("Choose a base modpack",[(i,n+(" (enabled)" if i in cfg["packs"] else "")) for i,n in items])
def setup_pack(root,cfg,ui):
    base=select_pack(root,cfg,ui)
    instance=v.validate_base(root,base)
    if not v.has_controlify(instance):
        ui.info(v.recommend_controlify(instance))
    d.choose_launch_account(v.prism(root),online=True)
    name=d.get_name(v.prism(root)/"instances"/base)
    if not ui.ask(f"Have you launched {name} online to its title screen after installing or changing its mods, then closed Minecraft and Prism? This is required to download Java, assets and native libraries."):
        ui.info("Open Prism from the manager and launch the modpack once first.")
        return
    server=ui.entry("Optional default server host[:port]. Leave blank to join LAN manually.",cfg["packs"].get(base,{}).get("server",""))
    path=v.enable(root,base,server)
    ui.info(f"Ready!\n\nIn PartyDeck choose {path.parent.name}, add one named PartyDeck profile per controller, and launch. Player instances will appear in Prism automatically. No import is needed.")
def offline_test(root,cfg,ui):
    base=select_pack(root,cfg,ui)
    d.require_closed(root)
    p=v.prism(root)
    account,_=d.choose_launch_account(p,online=True)
    ui.info("Prism will launch the base without an account chooser using your existing account. Reach the title screen, then exit Minecraft and Prism. This checks offline readiness without copying any worlds.")
    subprocess.run([str(p/cfg["prism_exe"]),"--launch",base,"--profile",account,"--offline",account],cwd=p)
    ui.info("If the title screen did not appear, open Prism normally and repair/download libraries before starting split-screen.")
def player_mode(root,cfg,ui):
    base=select_pack(root,cfg,ui,True)
    players=cfg["packs"][base]["players"]
    if not players: ui.info("No players have been launched for this modpack yet."); return
    name=ui.choose("Choose a player",[(n,f"{n} ({e['mode']})") for n,e in players.items()])
    mode=ui.choose("Mod updates", [("inherit","Follow base mods while preserving personal edits"),("independent","Independent — never sync mods")])
    v.set_mode(root,base,name,mode)
    ui.info("Saved. Independent instances keep their mods; returning to Inherit preserves edits detected since the last sync.")
def edit_controlify(root,ui):
    path=root/v.CONTROLIFY_FILE
    ui.info(f"These JSON values are merged into existing Controlify profiles before each split-screen launch. Unlisted settings are preserved. Use an empty object to disable overrides.\n\n{path}")
    editor=shutil.which("kate") or shutil.which("kwrite") or shutil.which("gedit") or shutil.which("mousepad")
    if editor: subprocess.Popen([editor,str(path)])
    else: ui.info("Open this file in a text editor from the file manager.")
def shortcut(root,ui):
    if d.proc_names() & {"steam","steamwebhelper"}:
        ui.info("Use Steam > Exit in Desktop Mode. Once Steam is completely closed, click OK. DeckSplit will not kill Steam.")
    steam=Path.home()/".local/share/Steam/userdata"
    if not steam.is_dir(): steam=Path.home()/".steam/steam/userdata"
    ids=[p.parent.name for p in steam.glob("*/config") if p.parent.name.isdigit()]
    account=ui.choose("Choose a Steam user",[(i,i) for i in ids]) if len(ids)>1 else None
    d.steam_shortcut(root,account)
    ui.info("Steam shortcut added or already present. Reopen Steam, disable Steam Input for Minecraft Split-screen, and leave forced Proton off.")
def desktop(root):
    path=Path.home()/".local/share/applications/decksplit-v4-manager.desktop"
    script=str(root/"Open DeckSplit v4.sh").replace("\\","\\\\").replace('"','\\"').replace('%','%%')
    payload=f'[Desktop Entry]\nType=Application\nName=DeckSplit v4 Manager\nExec="{script}"\nTerminal=false\nCategories=Game;\nIcon=applications-games\n'
    if not path.exists() or path.read_text()==payload: d.atomic(path,payload.encode(),0o644)
def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("--root",type=Path,default=d.DEFAULT_ROOT)
    for k in ("prism","partydeck"):
        parser.add_argument("--"+k+"-archive"); parser.add_argument("--"+k+"-tag")
    args=parser.parse_args(); root=args.root.expanduser().resolve()
    ui=Dialog()
    try:
        if not (root/"decksplit-v4.json").exists():
            if not ui.ask("Set up DeckSplit v0.4? Existing portable Prism and PartyDeck installations will be reused. Old instances and PartyDeck saves will not be deleted or migrated."): return 0
            with ui.working("Installing missing applications and setting up DeckSplit v0.4..."):
                v.initialize(root,args)
            desktop(root)
            ui.info("Install any modpack in Prism, add Controlify, launch Minecraft once to the title screen, then close Prism. Return here and enable that modpack.")
            if ui.ask("Add the Steam shortcut now? You can also add it later from the manager."):
                try: shortcut(root,ui)
                except (RuntimeError,OSError,ValueError,Cancelled) as e: ui.info(f"Shortcut not added. Retry from the manager. {e}")
        else: v.initialize(root,args)
        desktop(root)
        while True:
            cfg=v.state(root)
            try:
                try: action=ui.choose(f"DeckSplit v{v.VERSION} — Manage modpacks",[
                    ("prism","Open Prism Launcher / edit modpacks"),("enable","Enable or repair a modpack"),("offline","Test a base modpack offline"),("mode","Change player mod inheritance"),("controlify","Edit Controlify profile overrides"),("partydeck","Open PartyDeck"),("steam","Add Steam shortcut"),("exit","Exit")])
                except Cancelled: return 0
                if action=="exit": return 0
                if action=="prism": open_prism(root,cfg)
                if action=="enable": setup_pack(root,cfg,ui)
                if action=="offline": offline_test(root,cfg,ui)
                if action=="mode": player_mode(root,cfg,ui)
                if action=="controlify": edit_controlify(root,ui)
                if action=="partydeck":
                    d.require_closed(root)
                    p=root/"PartyDeck"; subprocess.run([str(p/cfg["partydeck_exe"])],cwd=p)
                if action=="steam": shortcut(root,ui)
            except Cancelled: continue
            except (RuntimeError,OSError,ValueError,KeyError) as e: ui.error(str(e))
    except Cancelled: return 0
    except (RuntimeError,OSError,ValueError,KeyError) as e:
        ui.error(str(e)); return 1
if __name__=="__main__": sys.exit(main())
