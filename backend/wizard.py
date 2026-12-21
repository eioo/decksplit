#!/usr/bin/env python3
"""Native desktop-dialog setup and management for DeckSplit."""
import argparse
import contextlib
import fcntl
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time
import traceback
import decksplit as d

TITLE="DeckSplit — Minecraft split-screen"
class Cancelled(Exception): pass

class Dialog:
    def __init__(self):
        self.tool=shutil.which("kdialog") or shutil.which("zenity")
        if not self.tool:
            raise RuntimeError("Graphical dialogs require KDialog or Zenity on the desktop. Use install.sh --cli as a fallback.")
        self.kde=Path(self.tool).name=="kdialog"
    def command(self,kde,zen):
        return [self.tool]+(["--title",TITLE]+kde if self.kde else ["--title="+TITLE]+zen)
    def run(self,kde,zen):
        return subprocess.run(self.command(kde,zen),stdout=subprocess.PIPE,text=True)
    def info(self,text):
        self.run(["--msgbox",text],["--info","--width=500","--text="+text])
    def error(self,text):
        self.run(["--error",text],["--error","--width=500","--text="+text])
    def ask(self,text,default=False):
        return self.run(["--yesno",text],["--question","--width=500","--text="+text]).returncode==0
    def entry(self,text,default=""):
        r=self.run(["--inputbox",text,default],["--entry","--width=500","--text="+text,"--entry-text="+default])
        if r.returncode: raise Cancelled
        return r.stdout.rstrip("\n").strip() or default
    def choose(self,text,items):
        if self.kde:
            args=["--menu",text]+[v for pair in items for v in pair]
            r=self.run(args,[])
        else:
            r=self.run([],["--list","--width=600","--height=400","--text="+text,"--column=Action","--column=Description"]+[v for pair in items for v in pair])
        if r.returncode: raise Cancelled
        selection=r.stdout.strip()
        if selection not in dict(items): raise Cancelled
        return selection
    @contextlib.contextmanager
    def working(self,text):
        # Non-blocking notification while synchronous download/sync runs.
        cmd=self.command(["--msgbox",text+"\n\nYou can dismiss this notice; DeckSplit continues working."],["--info","--width=500","--text="+text+"\n\nYou can dismiss this notice; DeckSplit continues working."])
        p=subprocess.Popen(cmd,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
        try: yield
        finally:
            if p.poll() is None: p.terminate()
            p.wait()

def open_prism(root,cfg,ui,wait=True):
    path=root/"PrismLauncher"/cfg["prism_exe"]
    if "prismlauncher" in d.proc_names():
        ui.info("Prism is already running. Close it before choosing this action if necessary.")
        return
    p=subprocess.Popen([str(path)],cwd=path.parent,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    if wait:
        # A detached launcher may return immediately; the wizard still validates below.
        p.wait()

def base_prepare(root,cfg,ui):
    prism=root/"PrismLauncher"
    while True:
        try:
            d.require_closed(root)
            ident=d.validate_base(prism)
        except (RuntimeError,OSError,ValueError) as err:
            choice=ui.choose(f"Step 2 of 4 — Prepare P1\n\n{err}\n\nCreate exactly one instance named P1, install Controlify, set up Java, launch Minecraft once, then close Prism and the game.",
                [("prism","Open Prism Launcher"),("retry","P1 is ready — check again"),("later","Finish later")])
            if choice=="later": raise Cancelled
            if choice=="prism": open_prism(root,cfg,ui)
        else:
            if ui.ask(f"Step 2 of 4 — P1 is ready ({ident}).\n\nDid you sign into an eligible Minecraft account, test the game and close Prism?\n\nContinue to player configuration?",True):
                return
            choice=ui.choose("Prepare base instance",[("prism","Open Prism"),("later","Finish later")])
            if choice=="later": raise Cancelled
            open_prism(root,cfg,ui)

def shortcut(root,ui):
    if d.proc_names() & {"steam","steamwebhelper"}:
        ui.info("Step 4 — Steam shortcut\n\nUse Steam > Exit in Desktop Mode. Once Steam is completely closed, click OK. DeckSplit won't kill Steam automatically.")
    try:
        d.steam_shortcut(root)
        ui.info("Steam shortcut added (or already present). Reopen Steam, then disable Steam Input for Minecraft Split-screen and leave forced Proton off.")
    except (RuntimeError,OSError,ValueError) as err:
        ui.error(f"Steam shortcut not changed:\n{err}\n\nYou can retry from the DeckSplit menu, or add play.sh manually.")

def prepare_offline(root,cfg,ui):
    """Use Prism itself to download files; test the offline path before PartyDeck."""
    d.require_closed(root)
    prism=root/"PrismLauncher"
    ident=d.validate_base(prism)
    name,_=d.choose_launch_account(prism,online=True)
    exe=prism/cfg["prism_exe"]
    if not ui.ask("Prepare P1 for offline split-screen?\n\nPrism will launch P1 online first to download its libraries. "
                  "Reach Minecraft's title screen, then exit Minecraft and close Prism. No world needs to be opened.",True):
        return
    subprocess.run([str(exe),"--launch",ident,"--profile",name],cwd=prism)
    d.require_closed(root)
    if not ui.ask("Did P1 reach the title screen online? Continue with an offline test?",True):
        return
    ui.info("The offline test uses the same account and the same type of launch as split-screen. "
            "Reach the title screen, then close Minecraft and Prism. If it fails, note Prism's error.")
    subprocess.run([str(exe),"--launch",ident,"--profile",name,"--offline",name],cwd=prism)
    d.require_closed(root)
    if not ui.ask("Did the offline test reach Minecraft's title screen without a prompt or missing-library error?",False):
        ui.error("Offline readiness is not confirmed. Resolve Prism's error before starting split-screen. "
                 "Use P1 > Edit > Version > Download All if libraries remain missing.")
        return
    d.publish(root,cfg,confirm=False)
    ui.info("Offline test confirmed and P1 mods published. Start PartyDeck normally.")

def handler_instructions(root,cfg,ui):
    auto = cfg.get("runtime_mode") == "partydeck-offline"
    try:
        path=d.register_handler(root)
        message=f"PartyDeck handler ready: {path.parent.name}."
    except (RuntimeError,OSError,ValueError) as err:
        message=(f"Automatic handler registration unavailable: {err}\n\n"
                 f"Use the existing handler, or import {root/'Minecraft-Splitscreen.pd2'} "
                 f"with game root {root/'PrismLauncher'}.")
    if auto:
        message += ("\n\nCreate or select one named PartyDeck profile per player (3–16 letters, digits or underscores). "
                    "Assign controllers and start. Minecraft will use those exact names in offline mode. "
                    "Prism must have an eligible Minecraft account; authenticated servers require online accounts.")
    else:
        message += "\n\nUse the configured profiles in slot order: " + ", ".join(p["name"] for p in cfg["players"])
    if ui.ask(message+"\n\nOpen PartyDeck now?",True):
        path=root/"PartyDeck"/cfg["partydeck_exe"]
        subprocess.Popen([str(path)],cwd=path.parent,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)

def install_desktop(root):
    # A stable app-menu entry for subsequent setup or management.
    path=Path.home()/".local/share/applications/decksplit-manager.desktop"
    script=str(root/"wizard.py").replace("\\","\\\\").replace('"','\\"').replace('%','%%')
    rootarg=str(root).replace("\\","\\\\").replace('"','\\"').replace('%','%%')
    payload=f'[Desktop Entry]\nType=Application\nName=DeckSplit Manager\nComment=Set up and manage Minecraft split-screen\nExec=python3 "{script}" --root "{rootarg}"\nTerminal=false\nCategories=Game;\nIcon=applications-games\n'
    # Do not silently take over another install's desktop entry.
    if path.exists() and path.read_text()!=payload:
        return
    d.atomic(path,payload.encode(),0o644)

def manage(root,ui):
    while True:
        cfg=d.load(root)
        auto=cfg.get("runtime_mode") == "partydeck-offline"
        selected=ui.choose("DeckSplit is configured. Choose an action.",[
            ("partydeck","Open PartyDeck (Desktop Mode)"),("prism","Open Prism to edit P1"),
            ("sync","Synchronize mods from P1"),("prepare","Prepare and test offline launch"),
            ("mode","Switch to manual online accounts" if auto else "Enable automatic PartyDeck player names (offline)"),
            *([] if auto else [("players","View player assignments"),("add","Add another player (up to 4)")]),
            ("server","Set or clear auto-join server"),("shortcut","Add or repair Steam shortcut"),
            ("handler","Register or repair PartyDeck handler"),("exit","Exit")])
        try:
            if selected=="exit": return
            if selected=="partydeck":
                p=root/"PartyDeck"/cfg["partydeck_exe"]
                subprocess.Popen([str(p)],cwd=p.parent,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
            elif selected=="prism": open_prism(root,cfg,ui)
            elif selected=="prepare": prepare_offline(root,cfg,ui)
            elif selected=="sync":
                if ui.ask("Close all games, Prism and PartyDeck before syncing. Mirror P1 mods to the players? Existing mods are backed up.",True):
                    with ui.working("Synchronizing mods…"):
                        d.publish(root,cfg,confirm=False)
                    ui.info("Mod snapshot updated. Each player's saves and controller settings have been preserved.")
            elif selected=="mode":
                if auto:
                    if not any(p.get("profile") for p in cfg["players"]):
                        ui.info("No manual accounts configured. Use PartyDeck offline mode for now.")
                        continue
                    if ui.ask("Return to the old slot-based online account mapping?",False):
                        d.require_closed(root)
                        cfg.pop("runtime_mode",None)
                        d.write_json(root/"decksplit.json",cfg)
                elif ui.ask("Use PartyDeck profile names as Minecraft offline names? Existing instances and saves are retained. "
                            "Offline names cannot join servers requiring authenticated accounts. Close games and PartyDeck first.",True):
                    d.enable_auto(root,cfg)
                    handler_instructions(root,cfg,ui)
            elif selected=="players":
                ui.info("\n".join(f"P{i+1}: {p['name']} — {p['instance']} — account: {p['profile']}" for i,p in enumerate(cfg["players"])))
            elif selected=="add":
                if len(cfg["players"])>=4:
                    ui.info("Four players are already configured."); continue
                ui.info("Make sure the new player's Minecraft account has been added in Prism. Close Minecraft, Prism and PartyDeck before continuing.")
                name=ui.entry("New player name")
                profile=ui.entry(f"Exact Prism account profile for {name}",name)
                if ui.ask(f"Add {name} as player {len(cfg['players'])+1}? Your existing players and worlds will be retained.",True):
                    with ui.working("Copying the P1 instance and publishing mods…"):
                        new_cfg=d.add_player(root,name,profile)
                    ui.info(f"Player {name} added. Use PartyDeck profile {name} in slot {len(new_cfg['players'])}.")
            elif selected=="server":
                address=ui.entry("Server host[:port]. Leave blank to clear.")
                if address.startswith("-") or any(c.isspace() for c in address): d.fail("Invalid server address")
                cfg["server"]=address
                d.write_json(root/"decksplit.json",cfg)
                ui.info("Server setting saved.")
            elif selected=="shortcut": shortcut(root,ui)
            elif selected=="handler": handler_instructions(root,cfg,ui)
        except (RuntimeError,OSError,ValueError) as err:
            ui.error(str(err))

def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("--root",type=Path,default=d.DEFAULT_ROOT)
    for k in ("prism","partydeck"):
        parser.add_argument("--"+k+"-archive")
        parser.add_argument("--"+k+"-tag")
    args=parser.parse_args()
    root=args.root.expanduser().resolve()
    ui=Dialog()
    d.prompt=ui.entry
    d.yes=ui.ask
    if os.geteuid()==0:
        ui.error("Run DeckSplit as your normal desktop user.");return 1
    root.mkdir(parents=True,exist_ok=True)
    with (root/".wizard.lock").open("a") as lock:
        try: fcntl.flock(lock,fcntl.LOCK_EX|fcntl.LOCK_NB)
        except BlockingIOError:
            ui.info("DeckSplit is already open for this installation.");return 0
        log=root/"setup.log"
        with log.open("a",encoding="utf-8") as file,contextlib.redirect_stdout(file),contextlib.redirect_stderr(file):
            try:
                if (root/"decksplit.json").exists():
                    d.refresh_manager(root)
                    install_desktop(root)
                    try: manage(root,ui)
                    except Cancelled: pass
                    return 0
                existing=(root/"setup-pending.json").exists() or (root/"PrismLauncher").exists() or (root/"PartyDeck").exists()
                if not ui.ask(("Resume your existing DeckSplit setup?" if existing else "Step 1 of 4 — Install DeckSplit")+
                          f"\n\nLocation: {root}\n\nExisting Prism instances and saves will not be overwritten. Continue?",True):
                    raise Cancelled
                # Prompt before launching the progress notice if recovering without checkpoint.
                pending=root/"setup-pending.json"
                if not pending.exists() and existing:
                    if not ui.ask("Reuse the existing extracted applications without replacing them?",True): raise Cancelled
                    d.yes=lambda *_: True
                with ui.working("Preparing Prism Launcher and PartyDeck… Downloads may take several minutes."):
                    cfg=d.prepare_install(root,args)
                d.yes=ui.ask
                install_desktop(root)
                base_prepare(root,cfg,ui)
                while True:
                    try:
                        if ui.ask("Step 3 of 4 — Players\n\nUse the names of selected PartyDeck profiles automatically? "
                                  "This uses Prism offline mode for local play. No extra Prism profiles or instances needed.",True):
                            d.enable_auto(root,cfg)
                        else:
                            d.setup_players(root,cfg)
                        break
                    except (RuntimeError,OSError,ValueError) as err:
                        # Preserve completed setup if a post-publish artifact write failed.
                        if (root/"decksplit.json").exists(): raise
                        if not ui.ask(f"Setup could not continue:\n{err}\n\nRetry player setup?",True): raise Cancelled
                pending.unlink(missing_ok=True)
                handler_instructions(root,cfg,ui)
                if ui.ask("Add the Minecraft Split-screen shortcut to Steam now?",True): shortcut(root,ui)
                ui.info("Setup complete! Reopen DeckSplit Manager from the applications menu or Open DeckSplit.sh in your installation folder whenever you want to update mods.")
                manage(root,ui)
            except (Cancelled,KeyboardInterrupt):
                ui.info("Setup paused. Your installed apps and P1 are preserved. Reopen DeckSplit to continue.")
            except Exception as err:
                traceback.print_exc(file=file);file.flush()
                ui.error(f"DeckSplit could not continue:\n{err}\n\nYour existing files were preserved. Reopen the installer to retry.\nLog: {log}")
                return 1
    return 0
if __name__=="__main__":
    try: sys.exit(main())
    except RuntimeError as err:
        print(err,file=sys.stderr);sys.exit(1)
