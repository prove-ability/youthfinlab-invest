import json
from pathlib import Path
import plistlib
import shutil
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import host


class HostTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        self.stage = root / "youthfinlab"
        self.app = host.prepare(host.APP, self.stage)
        (self.stage / "app.ibc").write_bytes(b"sample")
        self.bundle = root / "Hello.app"
        shutil.copytree(self.stage, self.bundle)
        (self.bundle / "hello.plan").write_bytes(b"plan")
        (self.bundle / "Hello").touch()
        self.plist = self.bundle / "Info.plist"
        self.plist.write_bytes(plistlib.dumps({
            "CFBundleIdentifier": "org.exact.skeleton",
            "CFBundleExecutable": "Hello", "MinimumOSVersion": "16.0"
        }))

    def test_single_provider(self):
        self.assertNotIn("rust", json.loads((self.stage / "app.json").read_bytes()))
        self.assertIn("rust", json.loads((host.APP / "app.json").read_bytes()))
        self.assertFalse((self.stage / "app.ts").exists())
        self.assertEqual(self.app["id"], "com.youthfinlab.mobile")
        self.assertEqual(len(list((self.stage / "assets").iterdir())), 12)

    def test_no_reuse(self):
        with self.assertRaises(FileExistsError):
            host.prepare(host.APP, self.stage)

    def test_target_flags(self):
        for target in ["device", "simulator"]:
            args = host.apple_args(target, self.stage)
            self.assertEqual(args[args.index("build")+1:][:2], [target, "core"])
            self.assertEqual("--manifest-id" in args, target == "simulator")
            self.assertEqual(args[-1], str(self.stage / "app.contract"))
        with self.assertRaises(ValueError):
            host.apple_args("android", self.stage)

    def test_device_identity(self):
        host.configure_identity(self.bundle, "device", self.app)
        result = plistlib.loads(self.plist.read_bytes())
        self.assertEqual(result["CFBundleIdentifier"], self.app["id"])
        self.assertEqual(result["CFBundleDisplayName"], "유스핀랩")
        self.assertEqual(result["MinimumOSVersion"], "16.0")

    def test_wrong_simulator(self):
        with self.assertRaises(ValueError):
            host.configure_identity(self.bundle, "simulator", self.app)

    def test_required_executable(self):
        (self.bundle / "Hello").unlink()
        with self.assertRaises(ValueError):
            host.configure_identity(self.bundle, "device", self.app)

    def test_stale_assets_or_carrier(self):
        host.verify_payload(self.bundle, self.stage)
        for name in ["app.ibc", *("assets/" + i for i in host.IMAGES)]:
            with self.subTest(name=name):
                (self.bundle / name).write_bytes(b"corrupt")
                with self.assertRaises(ValueError):
                    host.verify_payload(self.bundle, self.stage)
                shutil.copyfile(self.stage / name, self.bundle / name)

    def test_empty_plan(self):
        (self.bundle / "hello.plan").write_bytes(b"")
        with self.assertRaises(ValueError):
            host.verify_payload(self.bundle, self.stage)

    def test_refuse_overwrite(self):
        with patch.object(host, "run") as run:
            with self.assertRaises(FileExistsError):
                host.build("device", self.stage, self.app, self.bundle, None)
            run.assert_not_called()

    def test_simulator_signs_after_identity_and_runs_embedded_checks(self):
        host.configure_identity(self.bundle, "device", self.app)
        dst = self.bundle.parent / "Sim.app"
        result = json.dumps({"result": {"bundle": str(self.bundle)}})
        with patch.object(host, "run", return_value=subprocess.CompletedProcess([], 0, result)) as run:
            host.build("simulator", self.stage, self.app, dst, None)
        self.assertEqual(run.call_args_list[1].kwargs["env"]["YFL_IBC"],
                         str((self.bundle / "app.ibc").resolve()))
        commands = [c.args[0][:2] for c in run.call_args_list[2:]]
        self.assertEqual(commands, [["codesign", "--force"], ["codesign", "--verify"]])
        host.verify_payload(dst, self.stage)

    def test_failed_signing_does_not_publish_bundle(self):
        host.configure_identity(self.bundle, "device", self.app)
        dst = self.bundle.parent / "Failed.app"
        result = json.dumps({"result": {"bundle": str(self.bundle)}})
        with patch.object(host, "run", side_effect=[
            subprocess.CompletedProcess([], 0, result), None,
            subprocess.CalledProcessError(1, "codesign")
        ]):
            with self.assertRaises(subprocess.CalledProcessError):
                host.build("simulator", self.stage, self.app, dst, None)
        self.assertFalse(dst.exists())

    def test_device_stays_unsigned_and_does_not_install(self):
        dst = self.bundle.parent / "Device.app"
        result = json.dumps({"result": {"bundle": str(self.bundle)}})
        with patch.object(host, "run", return_value=subprocess.CompletedProcess([], 0, result)) as run:
            host.build("device", self.stage, self.app, dst, None)
        self.assertEqual(run.call_count, 2)
        host.verify_payload(dst, self.stage)
        self.assertEqual(plistlib.loads((dst / "Info.plist").read_bytes())["CFBundleIdentifier"],
                         self.app["id"])

    def test_exact_patch_is_ios_only_and_rejects_drift(self):
        path = self.stage / "terminal_companion.rs"
        shutil.copyfile(host.SDK / "engine/core-engine/src/terminal_companion.rs", path)
        original = path.read_text()
        host.guard_ios_colours(path)
        patched = path.read_text()
        guard = '#[cfg(not(target_os = "ios"))]'
        self.assertIn(guard + "\n    pub fn neutral_role(", patched)
        self.assertIn(guard + "\nfn contrast_ink(", patched)
        self.assertEqual(patched.replace(guard + "\n    pub fn", "pub fn")
                         .replace(guard + "\nfn", "fn"), original)
        with self.assertRaises(ValueError):
            host.guard_ios_colours(path)
