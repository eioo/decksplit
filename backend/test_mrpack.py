import contextlib
import hashlib
import io
import json
import tempfile
import unittest
import zipfile
from pathlib import Path
from unittest.mock import patch

import bridge
import decksplit as d
import decksplit4 as v
import mrpack


def index_doc(name="Fabulously Optimized", version="1.21-export", files=None):
    return {
        "formatVersion": 1,
        "game": "minecraft",
        "versionId": version,
        "name": name,
        "files": files
        if files is not None
        else [
            {
                "path": "mods/base.jar",
                "hashes": {"sha512": "00"},
                "env": {"client": True, "server": False},
                "downloads": ["https://example.invalid/base.jar"],
            }
        ],
        "dependencies": {"minecraft": "1.21", "fabric-loader": "0.16"},
    }


class TestMrpack(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name) / "root"
        self.prism = self.root / "PrismLauncher"
        self.instance = self.prism / "instances/foo"
        game = self.instance / "minecraft"
        (game / "mods").mkdir(parents=True)
        (game / "config").mkdir()
        (game / "mods/base.jar").write_text("indexed mod")
        (game / "config/demo.txt").write_text("keep me")
        (game / ".hidden").write_text("skip hidden")
        (game / "logs").mkdir()
        (game / "logs/latest.log").write_text("skip log")
        (self.instance / "instance.cfg").write_text("name=Fabulously Optimized\n")
        (self.instance / "mmc-pack.json").write_text(
            json.dumps(
                {
                    "components": [
                        {"uid": "net.minecraft", "version": "1.21"},
                        {"uid": "net.fabricmc.fabric-loader", "version": "0.16"},
                    ]
                }
            )
        )

    def add_index(self, doc=None):
        doc = doc or index_doc()
        folder = self.instance / "mrpack"
        folder.mkdir(exist_ok=True)
        raw = json.dumps(doc, indent=2).encode()
        (folder / "modrinth.index.json").write_bytes(raw)
        return doc, raw

    def snapshot(self):
        result = {}
        for path in sorted(self.instance.rglob("*")):
            if path.is_file():
                result[str(path)] = hashlib.sha256(path.read_bytes()).hexdigest()
        return result

    def test_uses_matching_prism_cached_original_without_mutating_instance(self):
        doc, _ = self.add_index()
        cache = self.prism / "cache/mrpack"
        cache.mkdir(parents=True)
        cached = cache / "original.mrpack"
        with zipfile.ZipFile(cached, "w") as archive:
            archive.writestr("modrinth.index.json", json.dumps(doc))
            archive.writestr("overrides/config/cached.txt", "cached original")
        before = self.snapshot()
        path, source = mrpack.export_mrpack(self.root, "foo")
        self.assertEqual(source, "prism-cache")
        self.assertEqual(path, self.root / "exports/Fabulously Optimized-1.21-export.mrpack")
        self.assertEqual(path.read_bytes(), cached.read_bytes())
        self.assertEqual(self.snapshot(), before)

    def test_rebuilds_from_instance_index_and_filters_overrides(self):
        self.add_index()
        before = self.snapshot()
        output = self.root / "custom/out.mrpack"
        path, source = mrpack.export_mrpack(self.root, "foo", output)
        self.assertEqual(source, "rebuilt")
        self.assertEqual(path, output)
        with zipfile.ZipFile(path) as archive:
            names = set(archive.namelist())
            self.assertIn("modrinth.index.json", names)
            self.assertIn("overrides/config/demo.txt", names)
            self.assertNotIn("overrides/mods/base.jar", names)
            self.assertNotIn("overrides/.hidden", names)
            self.assertNotIn("overrides/logs/latest.log", names)
            self.assertEqual(
                json.loads(archive.read("modrinth.index.json"))["name"],
                "Fabulously Optimized",
            )
        self.assertEqual(self.snapshot(), before)

    def test_generates_index_from_mmc_pack_and_modrinth_toml(self):
        index_dir = self.instance / "minecraft/mods/.index"
        index_dir.mkdir()
        (index_dir / "base.jar.pw.toml").write_text(
            'filename = "base.jar"\n'
            'side = "both"\n'
            '[download]\n'
            'url = "https://example.invalid/base.jar"\n'
            'hash = "abc123"\n'
            'hash-format = "sha512"\n'
        )
        before = self.snapshot()
        path, source = mrpack.export_mrpack(self.root, "foo")
        self.assertEqual(source, "generated")
        with zipfile.ZipFile(path) as archive:
            doc = json.loads(archive.read("modrinth.index.json"))
            self.assertEqual(doc["dependencies"], {"minecraft": "1.21", "fabric-loader": "0.16"})
            self.assertEqual(len(doc["files"]), 1)
            self.assertEqual(doc["files"][0]["path"], "mods/base.jar")
            self.assertEqual(doc["files"][0]["hashes"], {"sha512": "abc123"})
            self.assertNotIn("overrides/mods/base.jar", archive.namelist())
            self.assertIn("overrides/config/demo.txt", archive.namelist())
        self.assertEqual(self.snapshot(), before)

    def test_rejects_missing_minecraft_version_and_unsafe_output(self):
        (self.instance / "mmc-pack.json").write_text(json.dumps({"components": []}))
        with self.assertRaises(RuntimeError):
            mrpack.export_mrpack(self.root, "foo")
        self.add_index()
        target = self.root / "link.mrpack"
        outside = self.root / "outside.mrpack"
        outside.write_text("preserve")
        target.symlink_to(outside)
        with self.assertRaises(RuntimeError):
            mrpack.export_mrpack(self.root, "foo", target)
        self.assertEqual(outside.read_text(), "preserve")

    def test_bridge_rejects_generated_base_and_missing_state(self):
        self.add_index()
        generated = self.prism / "instances/decksplit-generated-1"
        (generated / "minecraft").mkdir(parents=True)
        (generated / "instance.cfg").write_text("name=Generated\n")
        (generated / "mmc-pack.json").write_text(
            json.dumps({"components": [{"uid": "net.minecraft", "version": "1.21"}]})
        )
        out, err = io.StringIO(), io.StringIO()
        with patch.object(d, "live_processes", return_value=[]), patch.object(
            v, "desktop_prism_closed"
        ), contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = bridge.main(
                ["--root", str(self.root), "export-mrpack", "--base-id", "decksplit-generated-1"]
            )
        self.assertEqual(code, 1)
        events = [json.loads(line) for line in out.getvalue().splitlines() if line.strip()]
        self.assertEqual(events[0]["code"], "invalid-base")
        self.assertFalse((self.root / "exports").exists())

    def test_configure_all_fullscreen_covers_every_safe_instance(self):
        other = self.prism / "instances/bar"
        other.mkdir(parents=True)
        (other / "instance.cfg").write_text("name=Bar\n")
        (other / "minecraft").mkdir()
        (other / "mmc-pack.json").write_text(
            json.dumps({"components": [{"uid": "net.minecraft", "version": "26.4.1"}]})
        )
        (other / "minecraft/options.txt").write_text("fullscreen:false\nexclusiveFullscreen:false\n")
        linked = self.prism / "instances/link-out"
        linked.symlink_to(other)
        updated = v.configure_all_fullscreen(self.root)
        self.assertEqual(updated, ["bar", "foo"])
        self.assertIn("fullscreen:true", (self.instance / "minecraft/options.txt").read_text())
        self.assertIn(
            "exclusiveFullscreen:true", (other / "minecraft/options.txt").read_text()
        )


if __name__ == "__main__":
    unittest.main()
