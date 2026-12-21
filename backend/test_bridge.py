import contextlib
import io
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
import unittest
import zipfile
from pathlib import Path
from unittest.mock import patch

import bridge
import decksplit as d
import decksplit4 as v

HERE = Path(__file__).resolve().parent
SECRET = "SUPERSECRET-ACCOUNT-TOKEN-123"


@contextlib.contextmanager
def capture():
    out, err = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        yield out, err


def json_lines(text):
    return [json.loads(line) for line in text.splitlines() if line.strip()]


class BridgeFixture:
    def __init__(self, root: Path):
        self.root = root
        self.prism = root / "PrismLauncher"
        self.prism.mkdir(parents=True)
        self.exe = self.prism / "PrismLauncher"
        self.exe.write_text("#!/bin/sh\nexit 0\n")
        self.exe.chmod(0o755)
        (self.prism / "libraries").mkdir()
        (self.prism / "accounts.json").write_text(
            json.dumps(
                {
                    "formatVersion": 3,
                    "accounts": [
                        {
                            "profile": {"name": "Owner", "id": "a" * 32},
                            "type": "MSA",
                            "entitlement": {"ownsMinecraft": True},
                            "active": True,
                            "accessToken": SECRET,
                        }
                    ],
                }
            )
        )
        self.base = self.make_instance("foo", "Fabulously Optimized", "1.21")

    def make_instance(self, ident: str, name: str, version: str) -> Path:
        inst = self.prism / "instances" / ident
        mods = inst / "minecraft/mods"
        mods.mkdir(parents=True)
        with zipfile.ZipFile(mods / "controlify.jar", "w") as archive:
            archive.writestr("fabric.mod.json", json.dumps({"id": "controlify", "version": "test"}))
        (mods / "base.jar").write_text("base")
        (inst / "minecraft/saves").mkdir()
        (inst / "minecraft/saves/world").write_text("base world")
        (inst / "instance.cfg").write_text(f"name={name}\n")
        (inst / "mmc-pack.json").write_text(json.dumps({"components": [{"uid": "net.minecraft", "version": version}]}))
        return inst


class TestBridge(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name) / "root"
        self.fx = BridgeFixture(self.root)
        self.prism = self.fx.prism
        self.patches = [
            patch.object(d, "require_closed"),
            patch.object(v, "desktop_prism_closed"),
            patch.object(d, "live_processes", return_value=[]),
        ]
        for item in self.patches:
            item.start()
        self.addCleanup(self.temp.cleanup)
        self.addCleanup(lambda: [item.stop() for item in self.patches])

    def run_bridge(self, *args):
        with capture() as (out, err):
            code = bridge.main(["--root", str(self.root), *args])
        return code, out.getvalue(), err.getvalue()

    def prepared_event(self, out):
        events = json_lines(out)
        return events, [e for e in events if e.get("event") == "prepared"][0]

    def test_list_packs_and_diagnose_are_read_only_and_nonsecret(self):
        signature = self.fx.base / "mmc-pack.json"
        before = signature.read_bytes()
        code, out, err = self.run_bridge("list-packs", "--json")
        self.assertEqual(code, 0, err)
        payload = json.loads(out)
        self.assertEqual(payload["schema_version"], 1)
        self.assertEqual(len(payload["packs"]), 1)
        pack = payload["packs"][0]
        self.assertEqual(
            pack,
            {
                "base_id": "foo",
                "display_name": "Fabulously Optimized",
                "version": "1.21",
                "controlify": True,
                "registered": False,
            },
        )
        self.assertFalse((self.root / "decksplit-v4.json").exists())
        self.assertEqual(signature.read_bytes(), before)

        self.fx.make_instance("decksplit-generated-1", "Fabulously Optimized - Kalle", "1.21")
        self.fx.make_instance("legacy-player-pack", "Legacy Player", "1.21")
        v.save(
            self.root,
            {
                "schema": 4,
                "prism_exe": "PrismLauncher",
                "packs": {
                    "foo": {
                        "base": "foo",
                        "name": "Fabulously Optimized",
                        "players": {"Legacy": {"id": "legacy-player-pack"}},
                    }
                },
            },
        )
        code, out, err = self.run_bridge("list-packs", "--json")
        self.assertEqual(code, 0, err)
        payload = json.loads(out)
        self.assertEqual([p["base_id"] for p in payload["packs"]], ["foo"])
        self.assertTrue(payload["packs"][0]["registered"])

        code, out, err = self.run_bridge("diagnose", "--json")
        self.assertEqual(code, 0, err)
        diag = json.loads(out)
        self.assertTrue(diag["prism_dir"])
        self.assertEqual(diag["prism_exe"], "PrismLauncher")
        self.assertTrue(diag["state_present"])
        self.assertEqual(diag["pack_count"], 1)
        self.assertEqual(diag["registered_player_count"], 1)
        self.assertTrue(diag["accounts_present"])
        self.assertNotIn(SECRET, out + err)
        self.assertNotIn("Owner", out + err)

    def test_prepare_creates_legacy_ids_without_handler_or_home(self):
        with patch.dict(os.environ, {"HOME": "/nonexistent/home"}):
            code, out, err = self.run_bridge(
                "prepare",
                "--base-id",
                "foo",
                "--player-alias",
                "Kalle",
                "--server",
                "192.168.1.50:25565",
            )
        self.assertEqual(code, 0, err)
        events, prepared = self.prepared_event(out)
        self.assertEqual([e["event"] for e in events], ["prepared"])
        ident = v.player_id("foo", "Kalle")
        self.assertEqual(prepared["instance_id"], ident)
        self.assertEqual(prepared["base_id"], "foo")
        self.assertEqual(prepared["player_alias"], "Kalle")
        self.assertTrue(prepared["controlify_detected"])
        self.assertEqual(prepared["warnings"], [])
        self.assertIn("fullscreen:true", prepared["fullscreen"])

        cfg = json.loads((self.root / "decksplit-v4.json").read_text())
        self.assertEqual(cfg["schema"], 4)
        pack = cfg["packs"]["foo"]
        self.assertEqual(pack["key"], v.key(str(self.root), "foo"))
        self.assertEqual(pack["base"], "foo")
        self.assertEqual(pack["handler"], f"Fabulously Optimized - DeckSplit {pack['key'][:6]}")
        self.assertEqual(pack["server"], "192.168.1.50:25565")
        self.assertEqual(pack["players"]["Kalle"]["id"], ident)
        self.assertEqual(pack["players"]["Kalle"]["mode"], "inherit")
        self.assertIn("last", pack["players"]["Kalle"])
        self.assertIn("overrides", pack["players"]["Kalle"])

        dest = self.prism / "instances" / ident
        self.assertEqual(d.get_name(dest), "Fabulously Optimized - Kalle")
        self.assertFalse((dest / "minecraft/saves").exists())
        self.assertTrue((dest / "minecraft/mods/controlify.jar").is_file())
        self.assertIn("UseAccountForInstance=true", (dest / "instance.cfg").read_text())
        self.assertIn("InstanceAccountId=" + "a" * 32, (dest / "instance.cfg").read_text())
        self.assertIn("fullscreen:true", (dest / "minecraft/options.txt").read_text())
        runtime = self.root / "v4-runtime" / pack["key"] / ident
        self.assertTrue((runtime / "libraries").is_symlink())
        self.assertIn(
            "InstanceDir=" + str(self.prism / "instances"),
            (runtime / "prismlauncher.cfg").read_text(),
        )
        self.assertFalse((self.root / "v4-handlers").exists())
        self.assertFalse((self.root / "PartyDeck").exists())
        self.assertNotIn(SECRET, out + err)

    def test_prepare_is_idempotent_and_validates_inputs(self):
        code, out, err = self.run_bridge("prepare", "--base-id", "foo", "--player-alias", "Kalle")
        self.assertEqual(code, 0, err)
        first = self.prepared_event(out)[1]["instance_id"]
        state_before = json.loads((self.root / "decksplit-v4.json").read_text())
        code, out, err = self.run_bridge("prepare", "--base-id", "foo", "--player-alias", "Kalle")
        self.assertEqual(code, 0, err)
        self.assertEqual(self.prepared_event(out)[1]["instance_id"], first)
        state_after = json.loads((self.root / "decksplit-v4.json").read_text())
        self.assertEqual(len(state_after["packs"]["foo"]["players"]), 1)
        self.assertEqual(state_before["packs"]["foo"]["players"], state_after["packs"]["foo"]["players"])

        for alias in ("ab", "bad-name", "Guest", "A" * 17):
            code, out, err = self.run_bridge("prepare", "--base-id", "foo", "--player-alias", alias)
            self.assertEqual(code, 1)
            self.assertEqual(json_lines(out)[0]["code"], "invalid-alias")
            self.assertIn("alias", err.lower())
        for server in ("bad host", "-option", "host:99999", "bad_host:25565"):
            code, out, err = self.run_bridge(
                "prepare", "--base-id", "foo", "--player-alias", "Kalle", f"--server={server}"
            )
            self.assertEqual(code, 1)
            self.assertEqual(json_lines(out)[0]["code"], "invalid-server")
        code, out, err = self.run_bridge(
            "prepare", "--base-id", "foo", "--player-alias", "Kalle", "--account", "bad!"
        )
        self.assertEqual(code, 1)
        self.assertEqual(json_lines(out)[0]["code"], "invalid-account")

        self.fx.make_instance("decksplit-generated-1", "Generated", "1.21")
        code, out, err = self.run_bridge("prepare", "--base-id", "decksplit-generated-1", "--player-alias", "Alina")
        self.assertEqual(code, 1)
        self.assertEqual(json_lines(out)[0]["code"], "invalid-base")
        code, out, err = self.run_bridge("prepare", "--base-id", "missing", "--player-alias", "Alina")
        self.assertEqual(code, 1)
        self.assertEqual(json_lines(out)[0]["code"], "invalid-base")

    def test_prepare_warns_without_controlify_but_succeeds(self):
        (self.fx.base / "minecraft/mods/controlify.jar").unlink()
        code, out, err = self.run_bridge("prepare", "--base-id", "foo", "--player-alias", "Kalle")
        self.assertEqual(code, 0, err)
        prepared = self.prepared_event(out)[1]
        self.assertFalse(prepared["controlify_detected"])
        self.assertEqual(len(prepared["warnings"]), 1)
        self.assertIn("Controlify not detected", prepared["warnings"][0])
        self.assertIn("Controlify not detected", err)
        self.assertIn("Controlify not detected", (self.root / "v4-logs/warnings.log").read_text())
        self.assertTrue((self.fx.prism / "instances" / v.player_id("foo", "Kalle") / "instance.cfg").is_file())

    def test_requested_account_validation_never_leaks_secrets(self):
        code, out, err = self.run_bridge(
            "prepare", "--base-id", "foo", "--player-alias", "Kalle", "--account", "Missing"
        )
        self.assertEqual(code, 1)
        events = json_lines(out)
        self.assertEqual(events[0]["event"], "error")
        self.assertEqual(events[0]["code"], "account-not-found")
        self.assertIn("Requested Prism account was not found", events[0]["message"])
        self.assertNotIn(SECRET, out + err)
        code, out, err = self.run_bridge(
            "prepare", "--base-id", "foo", "--player-alias", "Kalle", "--account", "Owner"
        )
        self.assertEqual(code, 0, err)
        self.assertNotIn(SECRET, out + err)
        self.assertNotIn("Owner", out)

    def test_launch_player_argv_exit_status_and_account_selection(self):
        calls = {}

        class FakeProc:
            pid = 4242

            def __init__(self, argv, **kwargs):
                calls["argv"] = argv
                calls["kwargs"] = kwargs

            def wait(self):
                return 7

        with (
            patch.dict(os.environ, {"HOME": "/nonexistent/home"}),
            patch.object(bridge.subprocess, "Popen", FakeProc),
            patch.object(bridge, "wait_for_java") as wait_java,
        ):
            code, out, err = self.run_bridge(
                "launch-player",
                "--base-id",
                "foo",
                "--player-alias",
                "Kalle",
                "--server",
                "192.168.1.50:25565",
                "--account",
                "Owner",
            )
        self.assertEqual(code, 7)
        ident = v.player_id("foo", "Kalle")
        runtime = self.root / "v4-runtime" / v.key(str(self.root), "foo") / ident
        self.assertEqual(
            calls["argv"],
            [
                str(self.fx.exe),
                "--dir",
                str(runtime),
                "--launch",
                ident,
                "--profile",
                "Owner",
                "--offline",
                "Kalle",
                "--server",
                "192.168.1.50:25565",
            ],
        )
        self.assertEqual(calls["kwargs"]["cwd"], runtime)
        self.assertIs(calls["kwargs"]["stdout"], calls["kwargs"]["stderr"])
        self.assertIsInstance(calls["kwargs"]["stdout"], io.StringIO)
        wait_java.assert_called_once()
        events = json_lines(out)
        self.assertEqual(
            [e["event"] for e in events],
            ["prepared", "starting", "child_started", "exited"],
        )
        self.assertEqual(events[-1]["exit_code"], 7)
        self.assertIsNone(events[-1]["signal"])
        self.assertNotIn(SECRET, out + err)

    def test_launch_player_returns_128_plus_signal(self):
        class FakeProc:
            pid = 1

            def __init__(self, argv, **kwargs):
                pass

            def wait(self):
                return -15

        with (
            patch.object(bridge.subprocess, "Popen", FakeProc),
            patch.object(bridge, "wait_for_java"),
        ):
            code, out, err = self.run_bridge(
                "launch-player", "--base-id", "foo", "--player-alias", "Kalle"
            )
        self.assertEqual(code, 143)
        self.assertEqual(json_lines(out)[-1]["signal"], 15)

    def _write_fake_launch_scripts(self, sleep_seconds: float = 1.2):
        fakebin = self.root / "fakebin"
        fakebin.mkdir()
        marker_pid = self.root / "java.pid"
        marker_args = self.root / "prism-args.txt"
        java = fakebin / "java"
        java.write_text(f"#!/bin/sh\nsleep {sleep_seconds}\n")
        java.chmod(0o755)
        prism = self.fx.exe
        prism.write_text(
            "#!/bin/sh\n"
            f'printf "%s\\n" "$*" > "{marker_args}"\n'
            "dir=; launch=\n"
            'while [ $# -gt 0 ]; do case "$1" in --dir) dir="$2"; shift 2;; --launch) launch="$2"; shift 2;; *) shift;; esac; done\n'
            'echo "fake prism stdout"\n'
            f'"{java}" "{self.prism}/instances/$launch" &\n'
            f'echo $! > "{marker_pid}"\n'
            "exit 0\n"
        )
        prism.chmod(0o755)
        return marker_pid, marker_args

    def test_lock_held_through_prism_exit_until_java_exits(self):
        marker_pid, marker_args = self._write_fake_launch_scripts()
        env = dict(os.environ, HOME="/nonexistent/home")
        start = time.monotonic()
        bridge_cmd = (
            "import sys; import bridge, decksplit4 as v; "
            "v.desktop_prism_closed=lambda root: None; "
            "sys.exit(bridge.main(sys.argv[1:]))"
        )
        proc = subprocess.Popen(
            [
                sys.executable,
                "-c",
                bridge_cmd,
                "--root",
                str(self.root),
                "launch-player",
                "--base-id",
                "foo",
                "--player-alias",
                "Kalle",
                "--account",
                "Owner",
            ],
            cwd=HERE,
            env=env,
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
        )
        try:
            deadline = time.monotonic() + 5
            while not marker_pid.exists() and time.monotonic() < deadline:
                if proc.poll() is not None:
                    break
                time.sleep(0.02)
            self.assertTrue(marker_pid.exists(), "fake Prism did not spawn fake Java")
            java_pid = int(marker_pid.read_text().strip())
            time.sleep(0.05)
            self.assertIsNone(proc.poll(), "bridge should wait for Java after Prism exits")
            second = subprocess.run(
                [
                    sys.executable,
                    "-c",
                    bridge_cmd,
                    "--root",
                    str(self.root),
                    "prepare",
                    "--base-id",
                    "foo",
                    "--player-alias",
                    "Kalle",
                ],
                cwd=HERE,
                env=env,
                text=True,
                capture_output=True,
                timeout=10,
            )
            self.assertEqual(second.returncode, 1)
            self.assertIn("already running", second.stdout + second.stderr)
            out, err = proc.communicate(timeout=15)
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.communicate()
        elapsed = time.monotonic() - start
        self.assertEqual(proc.returncode, 0, err)
        self.assertGreaterEqual(elapsed, 0.9, "lock/bridge returned before fake Java exit")
        self.assertNotIn("fake prism stdout", out)
        self.assertIn("fake prism stdout", err)
        events = json_lines(out)
        self.assertEqual([e["event"] for e in events], ["prepared", "starting", "child_started", "exited"])
        self.assertEqual(events[-1]["exit_code"], 0)
        self.assertNotIn(SECRET, out + err)
        self.assertIn("--offline Kalle", marker_args.read_text())
        self.assertIn("--profile Owner", marker_args.read_text())
        try:
            os.kill(java_pid, 0)
            alive = True
        except ProcessLookupError:
            alive = False
        self.assertFalse(alive)
        code, out, err = self.run_bridge("prepare", "--base-id", "foo", "--player-alias", "Kalle")
        self.assertEqual(code, 0, err)

    def test_java_running_matches_only_this_instance(self):
        dest = self.root / "PrismLauncher/instances/foo"
        runtime = self.root / "v4-runtime/key/foo"
        proc_dir = self.root / "fake-proc"
        proc_dir.mkdir()
        (proc_dir / "cmdline").write_bytes(b"java\x00-other-instance\x00")
        (proc_dir / "cwd").symlink_to(self.root / "elsewhere")
        self.assertFalse(bridge.java_running(self.root, dest, runtime, lister=lambda: [(proc_dir, "java")]))
        (proc_dir / "cmdline").write_bytes(f"java\x00{self.root}/PrismLauncher/instances/foo\x00".encode())
        self.assertTrue(bridge.java_running(self.root, dest, runtime, lister=lambda: [(proc_dir, "java")]))


if __name__ == "__main__":
    unittest.main()
