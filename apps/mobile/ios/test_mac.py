import plistlib
import struct
import subprocess
import tempfile
import unittest
import zlib
from pathlib import Path
from unittest.mock import patch

import mac


def phone(model, available=True):
    return {"deviceTypeIdentifier": "com.apple.CoreSimulator.SimDeviceType." + model,
            "isAvailable": available}


RUNTIME = "com.apple.CoreSimulator.SimRuntime.iOS-26-1"
DEVICES = {RUNTIME: [phone("iPhone-17-Pro-Max"), phone("iPhone-17")]}


class MacTest(unittest.TestCase):
    def test_lipo_input_precedes_architecture_list(self):
        binary = Path("YouthFinLab.app/Hello")
        with patch.object(mac.host, "run") as run:
            mac.verify_arm64(binary)
        run.assert_called_once_with(["xcrun", "lipo", binary, "-verify_arch", "arm64"])

    def test_runtime_order_is_numeric(self):
        devices = {**DEVICES, RUNTIME + "0": [phone("iPhone-17-Pro-Max")],
                   RUNTIME + "1": [phone("iPhone-17-Pro-Max", False)]}
        self.assertEqual(mac.choose(devices)[0], RUNTIME + "0")

    def test_no_available_phone(self):
        with self.assertRaises(RuntimeError):
            mac.choose({RUNTIME: [phone("iPhone-17-Pro-Max", False)]})

    def test_cleanup_only_created_simulator_on_error(self):
        import json
        with patch.object(mac, "capture", side_effect=[
            json.dumps({"devices": DEVICES}), "dedicated-id"
        ]), patch.object(mac.host, "run", side_effect=[
            subprocess.CalledProcessError(1, "build"), None
        ]) as run, self.assertRaises(subprocess.CalledProcessError):
            mac.simulator(Path("test.app"))
        self.assertEqual(run.call_args.args[0], ["xcrun", "simctl", "delete", "dedicated-id"])

    def test_opaque_valid_rgb_icon(self):
        data = mac.icon()
        self.assertEqual(data[:8], b"\x89PNG\r\n\x1a\n")
        self.assertEqual(struct.unpack(">IIBB", data[16:26]), (1024,1024,8,2))
        pos = 8
        chunks = {}
        while pos < len(data):
            n, tag = struct.unpack(">I4s", data[pos:pos+8])
            payload = data[pos+8:pos+8+n]
            crc, = struct.unpack(">I", data[pos+8+n:pos+12+n])
            self.assertEqual(crc, zlib.crc32(tag + payload))
            chunks[tag] = payload
            pos += n+12
        self.assertEqual(len(zlib.decompress(chunks[b"IDAT"])), 1024 * 3073)
        self.assertIn(b"IEND", chunks)

    def test_distribution_identity(self):
        info = {"CFBundleIdentifier":"com.youthfinlab.mobile"}
        mac.metadata(info, "1.0.0", "5.2", "26.2")
        self.assertEqual(plistlib.loads(plistlib.dumps(info))["CFBundleVersion"], "5.2")
        self.assertEqual(info["DTSDKName"], "iphoneos26.2")

    def test_bad_release_inputs(self):
        for version, build, sdk, app in [
            ("1.0.0", "1", "18.5", "com.youthfinlab.mobile"),
            ("1.0.0", "1", "26.0", "other"),
            ("beta", "1", "26", "com.youthfinlab.mobile"),
            ("1.0.0", "0", "26", "com.youthfinlab.mobile"),
            ("1.0.0", "1.100", "26", "com.youthfinlab.mobile")
        ]:
            with self.subTest(build=build, sdk=sdk), self.assertRaises(ValueError):
                mac.metadata({"CFBundleIdentifier":app}, version, build, sdk)

    def test_privacy_declarations(self):
        manifest = plistlib.loads(plistlib.dumps(mac.privacy_manifest()))
        self.assertFalse(manifest["NSPrivacyTracking"])
        self.assertEqual(manifest["NSPrivacyCollectedDataTypes"], [])
        self.assertEqual({api["NSPrivacyAccessedAPITypeReasons"][0]
                          for api in manifest["NSPrivacyAccessedAPITypes"]},
                         {"C617.1", "35F9.1"})

    def test_unsigned_archive_is_self_contained(self):
        with tempfile.TemporaryDirectory() as tmp:
            app = Path(tmp) / "YouthFinLab.app"
            app.mkdir()
            info = {"CFBundleIdentifier": "com.youthfinlab.mobile"}
            mac.metadata(info, "1.0.0", "8.1", "26.2")
            (app / "Info.plist").write_bytes(plistlib.dumps(info))
            (app / "app.ibc").write_bytes(b"carrier")
            result = mac.archive(app)
            props = plistlib.loads((result / "Info.plist").read_bytes())["ApplicationProperties"]
            self.assertEqual(props["CFBundleVersion"], "8.1")
            payload = result / "Products" / props["ApplicationPath"]
            self.assertEqual((payload / "app.ibc").read_bytes(), b"carrier")
            with self.assertRaises(FileExistsError):
                mac.archive(app)
