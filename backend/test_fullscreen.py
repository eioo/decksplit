import json
import tempfile
import unittest
import zipfile
from pathlib import Path
from unittest.mock import patch

import decksplit4 as v
import fullscreen


class TestFullscreenOptions(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name) / "root"
        self.prism = self.root / "PrismLauncher"
        self.instance = self.prism / "instances/foo"
        self.game = self.instance / "minecraft"
        self.game.mkdir(parents=True)
        (self.instance / "instance.cfg").write_text("name=Foo\n")
        (self.instance / "mmc-pack.json").write_text(
            json.dumps(
                {"components": [{"uid": "net.minecraft", "version": "26.4.1"}]}
            )
        )

    def configure(self, mode="exclusive"):
        with patch.dict(
            "os.environ", {"DECKSPLIT_FULLSCREEN_MODE": mode}, clear=False
        ):
            return v.configure_fullscreen(self.instance)

    def test_preserves_valid_options_and_marks_clean_start(self):
        options = self.game / "options.txt"
        original = (
            "version:5141\r\n"
            "renderDistance:8\r\n"
            "fullscreen:false\r\n"
            "exclusiveFullscreen:false\r\n"
            "startedCleanly:false\r\n"
        )
        options.write_bytes(original.encode())
        self.assertEqual(
            self.configure(), "fullscreen:true, exclusiveFullscreen:true"
        )
        text = options.read_text()
        self.assertIn("version:5141", text)
        self.assertIn("renderDistance:8", text)
        self.assertIn("fullscreen:true", text)
        self.assertIn("exclusiveFullscreen:true", text)
        self.assertIn("startedCleanly:true", text)
        self.assertNotIn("startedCleanly:false", text)
        self.assertEqual(text.count("fullscreen:true"), 1)
        self.assertEqual(text.count("exclusiveFullscreen:true"), 1)

    def test_seeds_missing_options_from_modpack_defaults(self):
        defaults = self.game / "config/modpack_defaults/options.txt"
        defaults.parent.mkdir(parents=True)
        defaults.write_bytes(
            b"version:5141\r\nrenderDistance:8\r\nguiScale:3\r\n"
        )
        self.configure()
        options = self.game / "options.txt"
        lines = [line for line in options.read_text().splitlines() if line.strip()]
        self.assertGreater(len(lines), fullscreen.MODRINTH_WORKAROUND_MAX_LINES)
        self.assertIn("version:5141", lines)
        self.assertIn("renderDistance:8", lines)
        self.assertIn("guiScale:3", lines)
        self.assertIn("fullscreen:true", lines)
        self.assertIn("exclusiveFullscreen:true", lines)
        self.assertIn("startedCleanly:true", lines)
        defaults_text = defaults.read_text()
        self.assertIn("fullscreen:true", defaults_text)
        self.assertIn("exclusiveFullscreen:true", defaults_text)

    def test_repairs_old_two_line_stub_without_version(self):
        options = self.game / "options.txt"
        options.write_text("fullscreen:true\nexclusiveFullscreen:true\n")
        defaults = self.game / "config/modpack_defaults/options.txt"
        defaults.parent.mkdir(parents=True)
        defaults.write_text("version:5141\nrenderDistance:8\n")
        self.configure()
        lines = options.read_text().splitlines()
        self.assertEqual(lines[0], "version:5141")
        self.assertIn("renderDistance:8", lines)
        self.assertIn("fullscreen:true", lines)
        self.assertIn("exclusiveFullscreen:true", lines)
        self.assertIn("startedCleanly:true", lines)

    def test_discovers_data_version_from_client_jar(self):
        jar = (
            self.prism
            / "libraries/com/mojang/minecraft/26.4.1/minecraft-26.4.1-client.jar"
        )
        jar.parent.mkdir(parents=True)
        with zipfile.ZipFile(jar, "w") as archive:
            archive.writestr("version.json", json.dumps({"world_version": 5141}))
        self.configure()
        text = (self.game / "options.txt").read_text()
        self.assertTrue(text.startswith("version:5141\n"))
        self.assertIn("fullscreen:true", text)
        self.assertIn("exclusiveFullscreen:true", text)
        self.assertIn("startedCleanly:true", text)

    def test_borderless_sets_exclusive_false(self):
        self.configure("borderless")
        text = (self.game / "options.txt").read_text()
        self.assertIn("fullscreen:true", text)
        self.assertIn("exclusiveFullscreen:false", text)

    def test_rejects_symlink_options(self):
        outside = self.root / "outside.txt"
        outside.write_text("do not change")
        (self.game / "options.txt").symlink_to(outside)
        with self.assertRaises(RuntimeError):
            self.configure()
        self.assertEqual(outside.read_text(), "do not change")


if __name__ == "__main__":
    unittest.main()
