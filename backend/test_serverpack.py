import os, json, subprocess, tempfile, unittest
from pathlib import Path
from unittest.mock import patch
import decksplit as d
import decksplit4 as v
import serverpack as s

class GeneratorTests(unittest.TestCase):
    def setUp(self):
        self.temp=tempfile.TemporaryDirectory()
        self.root=Path(self.temp.name)
        self.base=self.root/"PrismLauncher/instances/abc"
        (self.base/"minecraft/mods").mkdir(parents=True)
        (self.base/"instance.cfg").write_text("name=Fabulously Optimized\n")
        d.write_json(self.base/"mmc-pack.json",{"components":[{"uid":"net.minecraft","version":"26.4.1"},{"uid":"net.fabricmc.fabric-loader","version":"0.18.0"}]})
        v.save(self.root,{"packs":{},"schema":4})
        self.jar=self.root/"spc.jar";self.jar.touch()
        self.java=self.root/"java";self.java.touch()
    def tearDown(self): self.temp.cleanup()
    def test_select_base(self):
        self.assertEqual(s.select_base(self.root,"Fabulously Optimized"),"abc")
        self.assertEqual(s.select_base(self.root,"abc"),"abc")
        with self.assertRaises(RuntimeError): s.select_base(self.root,"missing")
    def test_generation(self):
        def fake(argv,**kwargs):
            self.assertIn(str(self.base/"minecraft"),argv)
            self.assertIn("-feelinglucky",argv)
            target=Path(argv[argv.index("--destination")+1])
            target.mkdir()
            (target/"start.sh").write_text("#!/bin/sh\n")
            (target/"variables.txt").write_text("MINECRAFT_VERSION=26.4.1\n")
            (target/"mods").mkdir()
            (target/"mods/server.jar").write_text("mock")
            return subprocess.CompletedProcess(argv,0)
        with patch.object(d,"require_closed"),patch.object(s,"get_spc",return_value=self.jar),patch.object(s,"select_java",return_value=self.java),patch.object(s.subprocess,"run",side_effect=fake):
            result=s.generate(self.root,"Fabulously Optimized")
            second=s.generate(self.root,"abc")
        self.assertTrue((result/"mods/server.jar").is_file())
        self.assertNotEqual(result,second)
        self.assertTrue((result/"start.sh").is_file())
        self.assertFalse((self.base/"minecraft/start.sh").exists())
    def test_generator_failure_does_not_publish(self):
        with patch.object(d,"require_closed"),patch.object(s,"get_spc",return_value=self.jar),patch.object(s,"select_java",return_value=self.java),patch.object(s.subprocess,"run",return_value=subprocess.CompletedProcess([],1)):
            with self.assertRaises(RuntimeError): s.generate(self.root,"abc")
        builds=self.root/"server-packs"/v.key("abc")
        self.assertEqual(len([p for p in builds.iterdir() if p.is_dir()]),0)
        self.assertTrue(list(builds.glob("*.log")))
    def test_corrupt_cached_jar_rejected(self):
        tools=self.root/"server-tools"; tools.mkdir()
        (tools/s.SPC_NAME).write_text("not the pinned jar")
        with self.assertRaises(RuntimeError): s.get_spc(self.root)
    def test_java_selects_21(self):
        (self.root/"PrismLauncher/java/test/bin").mkdir(parents=True)
        p=self.root/"PrismLauncher/java/test/bin/java";p.touch()
        with patch.object(s.shutil,"which",return_value="/bin/java"),patch.object(s,"java_major",side_effect=lambda p:21 if "test" in str(p) else 25):
            self.assertEqual(s.select_java(self.root),p)

class WrapperTests(unittest.TestCase):
    def setUp(self):
        self.temp=tempfile.TemporaryDirectory()
        self.root=Path(self.temp.name)
        self.generated=self.root/"server-packs/packkey/build"
        (self.generated/"mods").mkdir(parents=True)
        for f in ("start.sh","variables.txt","mods/test.jar"): (self.generated/f).touch()
        generator=self.root/"generate-server-files.sh"
        generator.write_text("#!/bin/bash\nprintf '%s\\n' "+str(self.generated)+"\n")
        self.bin=self.root/"bin"; self.bin.mkdir()
        self.log=self.root/"rsync-log"
        fake=self.bin/"rsync"; fake.write_text("#!/bin/bash\nprintf '%s\\n' \"$@\" > \"$TEST_RSYNC_LOG\"\n");fake.chmod(0o755)
        self.wrapper=self.root/"deploy-server.local.sh"
        self.template=Path(__file__).with_name("deploy-server.local.sh.example").read_text()
        self.env={**os.environ,"PATH":str(self.bin)+":"+os.environ["PATH"],"TEST_RSYNC_LOG":str(self.log)}
    def tearDown(self): self.temp.cleanup()
    def call(self,mode,*args):
        data=self.template.replace('DECKSPLIT_ROOT="$HOME/partydeck-minecraft"',f'DECKSPLIT_ROOT="{self.root}"').replace("minecraft@example.invalid","user@myserver").replace('DEPLOY_MODE="staging"',f'DEPLOY_MODE="{mode}"')
        data=data.replace("KEEP_REMOTE_MODS=()","KEEP_REMOTE_MODS=(\"lithium-*.jar\")")
        self.wrapper.write_text(data)
        return subprocess.run(["bash",str(self.wrapper),*args],env=self.env,capture_output=True,text=True)
    def test_staging_default_dry_run(self):
        self.assertEqual(self.call("staging").returncode,0)
        args=self.log.read_text().splitlines()
        self.assertIn("--dry-run",args)
        self.assertNotIn("--delete-delay",args)
        self.assertEqual(args[-1],"user@myserver:/srv/minecraft/incoming/packkey-build/")
    def test_mods_live_requires_confirmation(self):
        self.assertNotEqual(self.call("mods-only","--apply").returncode,0)
        self.assertFalse(self.log.exists())
    def test_mods_live_uses_backup_and_limited_scope(self):
        self.assertEqual(self.call("mods-only","--apply","--server-stopped").returncode,0)
        args=self.log.read_text().splitlines()
        self.assertNotIn("--dry-run",args)
        self.assertIn("--delete-delay",args)
        self.assertIn("--backup",args)
        self.assertIn("--exclude=lithium-*.jar",args)
        self.assertTrue(args[-2].endswith("/mods/"))
        self.assertTrue(args[-1].endswith("/mods/"))
    def test_empty_mods_guard(self):
        (self.generated/"mods/test.jar").unlink()
        self.assertNotEqual(self.call("mods-only","--apply","--server-stopped").returncode,0)
        self.assertFalse(self.log.exists())
if __name__=="__main__": unittest.main()
