#!/usr/bin/env python3
"""Generate a fresh server pack from a canonical Prism base instance."""
import argparse, hashlib, os, re, shutil, subprocess, sys, tempfile, time, urllib.request
from pathlib import Path
import decksplit as d
import decksplit4 as v

SPC_VERSION="9.5.1"
SPC_NAME=f"ServerPackCreator-{SPC_VERSION}.jar"
SPC_URL=f"https://github.com/Griefed/ServerPackCreator/releases/download/{SPC_VERSION}/{SPC_NAME}"
SPC_SHA256="261a15696b7738e57a293f2a7c2d467c8a08d027051fc2373be1872a397fb6c7"
def digest(path):
    h=hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda:f.read(1024*1024),b""): h.update(chunk)
    return h.hexdigest()
def get_spc(root,explicit=None):
    if explicit:
        path=explicit.expanduser().resolve()
        if not path.is_file(): d.fail("Specified ServerPackCreator JAR not found.")
        print(f"Using user-supplied ServerPackCreator JAR: {path}",file=sys.stderr)
        return path
    tools=root/"server-tools"
    tools.mkdir(exist_ok=True)
    path=tools/SPC_NAME
    if path.is_file() and not path.is_symlink() and digest(path)==SPC_SHA256: return path
    if path.exists() or path.is_symlink(): d.fail(f"Cached JAR failed its checksum: {path}. Remove or restore it before retry.")
    print(f"Downloading pinned ServerPackCreator {SPC_VERSION}...",file=sys.stderr)
    with tempfile.TemporaryDirectory(dir=tools,prefix=".download-") as temp:
        target=Path(temp)/SPC_NAME
        req=urllib.request.Request(SPC_URL,headers={"User-Agent":"DeckSplit-serverpack/0.4.3"})
        with urllib.request.urlopen(req,timeout=60) as response,target.open("wb") as out:
            size=0
            while chunk:=response.read(1024*1024):
                size+=len(chunk)
                if size>200*1024*1024: d.fail("Unexpectedly large ServerPackCreator asset.")
                out.write(chunk)
        if digest(target)!=SPC_SHA256: d.fail("ServerPackCreator SHA-256 verification failed. Nothing installed.")
        os.replace(target,path)
    return path
def java_major(executable):
    try:
        version=subprocess.run([str(executable),"-version"],stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,timeout=10,check=True)
        match=re.search(r'version\s+"(\d+)(?:\.(\d+))?',version.stdout)
        if match: return int(match[2]) if match[1]=="1" and match[2] else int(match[1])
    except (OSError,subprocess.SubprocessError): pass
    return 0
def select_java(root,explicit=None):
    if explicit:
        path=explicit.expanduser().resolve()
        if java_major(path)<21: d.fail("ServerPackCreator requires Java 21 or newer.")
        return path
    candidates=[]
    if shutil.which("java"): candidates.append(Path(shutil.which("java")))
    candidates += sorted((v.prism(root)/"java").glob("*/bin/java"))
    candidates += sorted((v.prism(root)/"java").glob("*/*/bin/java"))
    versions=[(java_major(p),p) for p in candidates]
    available=[(major,p) for major,p in versions if major>=21]
    if not available: d.fail("Java 21+ not found. Install Java or pass --java /path/to/bin/java. Prism's downloaded Java can be used.")
    # Prefer 21, the tested baseline documented by ServerPackCreator.
    return min(available,key=lambda a:a[0])[1]
def select_base(root,selector):
    candidates=v.bases(root,v.state(root))
    exact=[i for i,n in candidates if i==selector]
    if exact: return exact[0]
    byname=[i for i,n in candidates if n==selector]
    if len(byname)!=1: d.fail("Choose a unique base modpack by exact name or instance ID; use --list.")
    return byname[0]
def generate(root,selector,explicit_jar=None,explicit_java=None):
    d.require_closed(root)
    base_id=select_base(root,selector)
    base=v.prism(root)/"instances"/base_id
    game=d.game_dir(base)
    d.pack_signature(base)
    # SPC reads the manifest in the parent directory and works directly with
    # installed mod JARs. Do not copy a client's world or change Prism settings.
    home=root/"server-tools"/"spc-home"
    home.mkdir(parents=True,exist_ok=True)
    builds=root/"server-packs"/v.key(base_id)
    builds.mkdir(parents=True,exist_ok=True)
    with v.lock(root/"v4-locks"/"serverpack.lock",True):
        jar=get_spc(root,explicit_jar)
        java=select_java(root,explicit_java)
        stamp=time.strftime("%Y%m%d-%H%M%S")+"-"+str(time.time_ns())[-9:]
        final=builds/stamp
        log=builds/(stamp+".log")
        with tempfile.TemporaryDirectory(dir=builds,prefix=".build-") as temp:
            stage=Path(temp)/"pack"
            argv=[str(java),"-Djava.awt.headless=true","-jar",str(jar),"--home",str(home),"-feelinglucky",str(game),"--destination",str(stage)]
            print(f"Generating {d.get_name(base)} with ServerPackCreator; log: {log}",file=sys.stderr)
            # stdout is reserved for the final path, suitable for a wrapper.
            with log.open("w") as f:
                result=subprocess.run(argv,stdout=f,stderr=subprocess.STDOUT,stdin=subprocess.DEVNULL,cwd=home)
            if result.returncode!=0: d.fail(f"ServerPackCreator failed (exit {result.returncode}). See {log}")
            if not stage.is_dir() or stage.is_symlink() or not (stage/"start.sh").is_file() or not (stage/"variables.txt").is_file():
                d.fail(f"Incomplete server pack: start.sh or variables.txt missing. See {log}")
            d.reject_links(stage)
            if not (stage/"mods").exists(): (stage/"mods").mkdir()
            if not (stage/"mods").is_dir(): d.fail("Unexpected generated mods path.")
            if final.exists(): d.fail("Build path collision.")
            stage.rename(final)
        print(f"Server pack ready: {final}",file=sys.stderr)
        return final
def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("pack",nargs="?",help="exact Prism base name or instance ID")
    parser.add_argument("--root",type=Path,default=d.DEFAULT_ROOT)
    parser.add_argument("--list",action="store_true",help="list base instance IDs and names")
    parser.add_argument("--spc-jar",type=Path,help="use an explicitly supplied local SPC jar instead of pinned download")
    parser.add_argument("--java",type=Path,help="path to Java 21+ executable")
    a=parser.parse_args()
    root=a.root.expanduser().resolve()
    try:
        if a.list:
            for i,n in v.bases(root,v.state(root)): print(f"{i}\t{n}")
            return 0
        if not a.pack: parser.error("provide a modpack name or --list")
        print(generate(root,a.pack,a.spc_jar,a.java))
        return 0
    except (OSError,RuntimeError,ValueError,KeyError) as e:
        print("DeckSplit server generator:",e,file=sys.stderr); return 1
if __name__=="__main__": sys.exit(main())
