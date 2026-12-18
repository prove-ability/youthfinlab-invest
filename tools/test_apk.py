import io
import unittest
from zipfile import ZipFile
from verify_apk import inspect

ID = "package: name='com.youthfinlab.mobile' versionCode='1'"


class Android(unittest.TestCase):
    def package(self, data=b"ibex", abi="arm64-v8a"):
        z = ZipFile(io.BytesIO(), "w")
        self.addCleanup(z.close)
        z.writestr(f"lib/{abi}/libexact.so", b"native")
        if data is not None:
            z.writestr("assets/app.ibc", data)
        return z

    def test_carrier(self):
        self.assertEqual(inspect(self.package(), ID), b"ibex")

    def test_wrong_identity(self):
        for value in ["", ID.replace("mobile", "mobile.debug")]:
            with self.assertRaises(ValueError):
                inspect(self.package(), value)

    def test_incomplete_package(self):
        for pkg in [self.package(None), self.package(b""), self.package(abi="x86")]:
            with self.assertRaises(ValueError):
                inspect(pkg, ID)
