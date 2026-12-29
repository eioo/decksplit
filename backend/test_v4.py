import json, tempfile, unittest, os, zipfile
from pathlib import Path
from unittest.mock import patch
import decksplit4 as v
import decksplit as d

class TestV4(unittest.TestCase):
    def setUp(self):
        self.temp=tempfile.TemporaryDirectory()
        self.root=Path(self.temp.name)
        self.prism=self.root/"PrismLauncher"
        self.data=self.root/"partydeck-data"
        self.prism.mkdir()
        (self.prism/"PrismLauncher").write_text("")
        (self.prism/"PrismLauncher").chmod(0o755)
        self.base=self.create("foo","Fabulously Optimized")
        self.create("bar","Tekkit")
        v.save(self.root,{"schema":4,"packs":{},"prism_exe":"PrismLauncher"})
        self.closed=patch.object(d,"require_closed");self.closed.start()
        self.enable("foo")
    def test_controlify_detection(self):
        mods=self.base/"minecraft/mods"
        jar=mods/"controlify.jar"
        self.assertTrue(v.has_controlify(self.base))
        jar.rename(mods/"renamed.jar")
        self.assertTrue(v.has_controlify(self.base))
        (mods/"renamed.jar").rename(mods/"renamed.jar.disabled")
        self.assertFalse(v.has_controlify(self.base))
        with zipfile.ZipFile(jar,"w") as archive: archive.writestr("fabric.mod.json",'{"id":"controlify_addon"}')
        self.assertFalse(v.has_controlify(self.base))
        # Non-blocking registration even without Controlify.
        self.assertTrue(self.enable("foo").is_file())
    def test_controlify_neoforge(self):
        jar=self.base/"minecraft/mods/controlify.jar"
        with zipfile.ZipFile(jar,"w") as archive:
            archive.writestr("META-INF/neoforge.mods.toml",'[[mods]]\nmodId="controlify"\nversion="1"\n')
        self.assertTrue(v.has_controlify(self.base))
        with zipfile.ZipFile(jar,"w") as archive:
            archive.writestr("META-INF/neoforge.mods.toml",'[[mods]]\nmodId="other"\n[[dependencies.other]]\nmodId="controlify"\n')
        self.assertFalse(v.has_controlify(self.base))
        with zipfile.ZipFile(jar,"w") as archive:
            archive.writestr("META-INF/neoforge.mods.toml",'mods = [{modId = \'controlify\', version = \'4.1.0\'}]\ndependencies.controlify = [{modId = \'minecraft\'}]\n')
        self.assertTrue(v.has_controlify(self.base))
        with zipfile.ZipFile(jar,"w") as archive:
            archive.writestr("META-INF/neoforge.mods.toml",'mods = [{modId = \'other\', version = \'1\'}]\ndependencies.other = [{modId = \'controlify\'}]\n')
        self.assertFalse(v.has_controlify(self.base))
    def test_merge_controlify_profiles(self):
        _,_,_,p=self.player()
        folder=p/"minecraft/config/controlify";folder.mkdir(parents=True)
        doc={"schema_version":17,"generic":{"guide":{"ingame_gui_scale":1,"screen_gui_scale":1,"verbosity":"full"},"auto_jump":False},"gyro":{"enabled":True}}
        for n in (1,2): d.write_json(folder/f"profile-{n}.json",doc)
        d.write_json(folder/"device-1.json",doc)
        d.write_json(self.root/v.CONTROLIFY_FILE,v.CONTROLIFY_DEFAULTS)
        self.assertEqual(v.apply_controlify_overrides(self.root,p),2)
        for n in (1,2):
            out=json.loads((folder/f"profile-{n}.json").read_text())
            self.assertEqual(out["generic"]["guide"],{"ingame_gui_scale":2,"screen_gui_scale":2,"verbosity":"full"})
            self.assertEqual(out["gyro"],doc["gyro"])
            self.assertEqual(out["schema_version"],17)
        self.assertEqual(json.loads((folder/"device-1.json").read_text()),doc)
        self.assertEqual(len(list((p/".decksplit-backups/controlify").glob("*.json"))),2)
        self.assertEqual(v.apply_controlify_overrides(self.root,p),0)
    def test_controlify_no_profile_or_invalid(self):
        _,_,_,p=self.player()
        d.write_json(self.root/v.CONTROLIFY_FILE,v.CONTROLIFY_DEFAULTS)
        self.assertEqual(v.apply_controlify_overrides(self.root,p),0)
        folder=p/"minecraft/config/controlify";folder.mkdir(parents=True)
        target=folder/"profile-1.json";target.write_text("invalid json")
        self.assertEqual(v.apply_controlify_overrides(self.root,p),0)
        self.assertEqual(target.read_text(),"invalid json")
        d.write_json(self.root/v.CONTROLIFY_FILE,{"schema_version":99})
        self.assertEqual(v.apply_controlify_overrides(self.root,p),0)
    def test_controlify_override_upgrade_preserves_edits(self):
        v.initialize(self.root)
        path=self.root/v.CONTROLIFY_FILE
        self.assertEqual(json.loads(path.read_text()),v.CONTROLIFY_DEFAULTS)
        d.write_json(path,{})
        v.initialize(self.root)
        self.assertEqual(json.loads(path.read_text()),{})
        self.assertEqual(json.loads(Path(__file__).with_name(v.CONTROLIFY_FILE).read_text()),v.CONTROLIFY_DEFAULTS)
    def tearDown(self):
        self.closed.stop();self.temp.cleanup()
    def create(self,i,name):
        p=self.prism/"instances"/i
        mods=p/"minecraft/mods";mods.mkdir(parents=True)
        with zipfile.ZipFile(mods/"controlify.jar","w") as archive:
            archive.writestr("fabric.mod.json",json.dumps({"id":"controlify","version":"test"}))
        (mods/"base.jar").write_text("a")
        (p/"minecraft/saves").mkdir()
        (p/"minecraft/saves/world").write_text("base world")
        (p/"instance.cfg").write_text("name="+name+"\n")
        (p/"mmc-pack.json").write_text(json.dumps({"components":[{"uid":"net.minecraft","version":"1.21"}]}))
        return p
    def enable(self,i):
        return v.enable(self.root,i,data=self.data)
    def player(self,name="Kalle",base="foo"):
        cfg=v.state(self.root);pack=cfg["packs"][base]
        entry,target=v.ensure_player(self.root,pack,name)
        v.save(self.root,cfg)
        return cfg,pack,entry,target
    def test_handlers(self):
        second=self.enable("bar"); first=self.enable("foo")
        self.assertNotEqual(first,second)
        self.assertEqual(len(list((self.data/"handlers").glob("*/handler.json"))),2)
        for f in (first,second):
            h=json.loads(f.read_text());self.assertTrue(h["overrides"]["profile_unique_dirs"])
            self.assertTrue((Path(h["path_gameroot"])/"launch.sh").exists())
            self.assertEqual(len(list(Path(h["path_gameroot"]).iterdir())),1)
    def test_instances(self):
        _,_,_,a=self.player();_,_,_,b=self.player("Alina")
        self.enable("bar");_,_,_,c=self.player(base="bar")
        self.assertEqual(d.get_name(a),"Fabulously Optimized - Kalle")
        self.assertEqual(d.get_name(b),"Fabulously Optimized - Alina")
        self.assertEqual(d.get_name(c),"Tekkit - Kalle")
        self.assertEqual(len({a,b,c}),3)
        self.assertFalse((a/"minecraft/saves").exists())
        self.assertEqual(set(i for i,n in v.bases(self.root,v.state(self.root))),{"foo","bar"})
    def test_mod_updates_and_overrides(self):
        cfg,pack,e,p=self.player()
        mods=p/"minecraft/mods";base=self.base/"minecraft/mods"
        (mods/"personal.jar").write_text("private")
        (mods/"base.jar").unlink()
        (base/"base.jar").write_text("b")
        (base/"extra.jar").write_text("new")
        v.synchronize(self.root,pack,e,p)
        self.assertFalse((mods/"base.jar").exists())
        self.assertEqual((mods/"personal.jar").read_text(),"private")
        self.assertEqual((mods/"extra.jar").read_text(),"new")
        (base/"extra.jar").write_text("changed")
        v.synchronize(self.root,pack,e,p)
        self.assertEqual((mods/"extra.jar").read_text(),"changed")
        (base/"extra.jar").unlink()
        v.synchronize(self.root,pack,e,p)
        self.assertFalse((mods/"extra.jar").exists())
        self.assertTrue(list((p/".decksplit-backups").iterdir()))
    def test_independent(self):
        _,pack,e,p=self.player();e["mode"]="independent"
        (self.base/"minecraft/mods/new.jar").write_text("new")
        v.synchronize(self.root,pack,e,p)
        self.assertFalse((p/"minecraft/mods/new.jar").exists())
    def test_loader_change_blocked(self):
        _,pack,e,p=self.player()
        (self.base/"mmc-pack.json").write_text(json.dumps({"components":[{"uid":"net.minecraft","version":"1.22"}]}))
        with self.assertRaises(RuntimeError): v.synchronize(self.root,pack,e,p)
    def test_existing_unmanaged_collision(self):
        self.create("custom","Fabulously Optimized - Alina")
        with self.assertRaises(RuntimeError):self.player("Alina")
    def test_launch(self):
        aid="a"*32
        d.write_json(self.prism/"accounts.json",{"formatVersion":3,"accounts":[{"profile":{"name":"Owner","id":aid},"type":"MSA","entitlement":{"ownsMinecraft":True},"active":True}]})
        (self.prism/"libraries").mkdir()
        d.write_json(self.root/v.CONTROLIFY_FILE,v.CONTROLIFY_DEFAULTS)
        base_profile=self.base/"minecraft/config/controlify/profile-1.json"
        d.write_json(base_profile,{"schema_version":17,"generic":{"guide":{"ingame_gui_scale":1,"screen_gui_scale":1}}})
        game=self.data/"tmp/game-0";game.mkdir(parents=True)
        home=self.data/"profiles/Kalle/home"
        with patch.dict(os.environ,{"HOME":str(home)}),patch.object(v,"desktop_prism_closed"),patch.object(d,"live_processes",return_value=[]),patch.object(subprocess_stub:=v.subprocess,"call",return_value=0) as call:
            self.assertEqual(v.launch(self.root,"foo",game),0)
            argv=call.call_args.args[0]
            self.assertEqual(argv[-4:],["--profile","Owner","--offline","Kalle"])
            r=Path(argv[2]);self.assertTrue((r/"libraries").is_symlink())
            self.assertIn("InstanceDir="+str(self.prism/"instances"),(r/"prismlauncher.cfg").read_text())
            target=self.prism/"instances"/argv[4]
            self.assertIn("fullscreen:true",(target/"minecraft/options.txt").read_text())
            self.assertIn("InstanceAccountId="+aid,(target/"instance.cfg").read_text())
            self.assertEqual(json.loads((target/"minecraft/config/controlify/profile-1.json").read_text())["generic"]["guide"]["ingame_gui_scale"],2)
            self.assertEqual(json.loads(base_profile.read_text())["generic"]["guide"]["ingame_gui_scale"],1)
    def test_fullscreen_modern_exclusive(self):
        _,_,_,p=self.player()
        (p/"mmc-pack.json").write_text(json.dumps({"components":[{"uid":"net.minecraft","version":"26.4.1"}]}))
        opts=p/"minecraft/options.txt"
        opts.write_text("fullscreen:false\nexclusiveFullscreen:false\nrenderDistance:8\n")
        with patch.dict(os.environ,{"DECKSPLIT_FULLSCREEN_MODE":"exclusive"}):
            self.assertEqual(v.configure_fullscreen(p),"fullscreen:true, exclusiveFullscreen:true")
            v.configure_fullscreen(p)
        self.assertEqual(opts.read_text(),"fullscreen:true\nexclusiveFullscreen:true\nrenderDistance:8\nstartedCleanly:true\n")
        self.assertIn("fullscreen:true",(self.base/"minecraft/options.txt").read_text())
    def test_enable_sets_fullscreen_for_all_instances(self):
        self.assertIn("fullscreen:true",(self.base/"minecraft/options.txt").read_text())
        other=self.prism/"instances/bar"
        self.assertIn("fullscreen:true",(other/"minecraft/options.txt").read_text())
        opts=other/"minecraft/options.txt"
        opts.write_text("fullscreen:false\nexclusiveFullscreen:false\n")
        (other/"mmc-pack.json").write_text(json.dumps({"components":[{"uid":"net.minecraft","version":"26.4.1"}]}))
        with patch.dict(os.environ,{"DECKSPLIT_FULLSCREEN_MODE":"exclusive"}):
            self.assertEqual(v.configure_all_fullscreen(self.root),["bar","foo"])
        self.assertEqual(opts.read_text(),"fullscreen:true\nexclusiveFullscreen:true\nstartedCleanly:true\n")
    def test_fullscreen_borderless_override(self):
        _,_,_,p=self.player()
        (p/"mmc-pack.json").write_text(json.dumps({"components":[{"uid":"net.minecraft","version":"26.4.1"}]}))
        with patch.dict(os.environ,{"DECKSPLIT_FULLSCREEN_MODE":"borderless"}): v.configure_fullscreen(p)
        self.assertIn("exclusiveFullscreen:false",(p/"minecraft/options.txt").read_text())
    def test_legacy_fullscreen(self):
        _,_,_,p=self.player()
        v.configure_fullscreen(p)
        self.assertEqual((p/"minecraft/options.txt").read_text(),"fullscreen:true\nstartedCleanly:true\n")
    def test_slot_size_optional(self):
        _,_,_,p=self.player()
        with patch.dict(os.environ,{"DECKSPLIT_MATCH_SLOT_SIZE":"1","DISPLAY":":42"}),patch.object(v.subprocess,"run") as run:
            run.return_value.stdout="Screen 0: minimum 16 x 16, current 1280 x 400, maximum 8192 x 8192"
            v.match_slot_size(p)
            self.assertIn("MinecraftWinWidth=1280",(p/"instance.cfg").read_text())
            self.assertIn("MinecraftWinHeight=400",(p/"instance.cfg").read_text())
    def test_launch_without_controlify_proceeds(self):
        (self.base/"minecraft/mods/controlify.jar").unlink()
        aid="a"*32
        d.write_json(self.prism/"accounts.json",{"formatVersion":3,"accounts":[{"profile":{"name":"Owner","id":aid},"type":"MSA","entitlement":{"ownsMinecraft":True},"active":True}]})
        game=self.data/"tmp/game-0";game.mkdir(parents=True)
        home=self.data/"profiles/Kalle/home"
        with patch.dict(os.environ,{"HOME":str(home),"DBUS_SESSION_BUS_ADDRESS":""}),patch.object(v,"desktop_prism_closed"),patch.object(d,"live_processes",return_value=[]),patch.object(v.subprocess,"call",return_value=0) as call:
            self.assertEqual(v.launch(self.root,"foo",game),0)
            call.assert_called_once()
        self.assertIn("Controlify not detected",(self.root/"v4-logs/warnings.log").read_text())
    def test_runtime_heals_duplicate_java_directory(self):
        _,pack,e,p=self.player()
        canonical=self.prism/"java"
        runtime=self.root/"v4-runtime"/pack["key"]/e["id"]
        (canonical/"runtime-25").mkdir(parents=True)
        (canonical/"runtime-25/java").write_text("shared")
        (runtime/"java/runtime-25").mkdir(parents=True)
        (runtime/"java/runtime-25/java").write_text("shared")
        (runtime/"java/runtime-25/extra").write_text("preserved")
        r=v.runtime(self.root,pack,e,p)
        self.assertTrue((r/"java").is_symlink())
        self.assertEqual((r/"java").resolve(),canonical.resolve())
        self.assertEqual((canonical/"runtime-25/java").read_text(),"shared")
        self.assertEqual((canonical/"runtime-25/extra").read_text(),"preserved")
        self.assertFalse((runtime/"java").is_dir() and not (runtime/"java").is_symlink())
        self.assertTrue((r/"libraries").is_symlink())
        self.assertTrue((r/"assets").is_symlink())
    def test_runtime_creates_missing_shared_source_and_rejects_conflict(self):
        _,pack,e,p=self.player()
        runtime=self.root/"v4-runtime"/pack["key"]/e["id"]
        self.assertFalse((self.prism/"java").exists())
        r=v.runtime(self.root,pack,e,p)
        self.assertTrue((r/"java").is_symlink())
        self.assertTrue((self.prism/"java").is_dir())
        other=self.player("Alina")[2]
        (self.prism/"java/runtime-25").mkdir()
        (self.prism/"java/runtime-25/java").write_text("canonical")
        other_runtime=self.root/"v4-runtime"/pack["key"]/other["id"]
        (other_runtime/"java/runtime-25").mkdir(parents=True)
        (other_runtime/"java/runtime-25/java").write_text("conflicting")
        with self.assertRaises(RuntimeError):
            v.runtime(self.root,pack,other,p)
        self.assertEqual((other_runtime/"java/runtime-25/java").read_text(),"conflicting")
        self.assertEqual((self.prism/"java/runtime-25/java").read_text(),"canonical")
    def test_settings_sections(self):
        p=self.root/"test.cfg";p.write_text("[General]\nold=x\n[UI]\nfoo=y\n")
        v.settings(p,{"InstanceDir":"/some path"})
        self.assertIn("InstanceDir=/some path\n[UI]",p.read_text())

if __name__=="__main__":unittest.main()
