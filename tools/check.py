"""Fast repository checks. Run against a staged tree or CI checkout."""
import json
from pathlib import Path
import re
import subprocess
import unittest

ROOT = Path(__file__).resolve().parents[1]
REV = "85165bccea6c3f0641b45168215ca7f9f8ae5ff4"


def allowed(name):
    path = Path(name.lower())
    if any(p.startswith((".env", ".dev.vars")) or p in
           {"data", "private", "secrets", ".exact", "target"} for p in path.parts):
        return False
    return path.suffix in {
        ".md", ".rs", ".toml", ".lock", ".py", ".ts", ".yml", ".contract"
    } or path.name in {".gitignore", ".gitattributes"} or name == "apps/mobile/app.json" or bool(
        re.fullmatch(r"apps/mobile/assets/(story[0-3][0-6]|badge[0-2]|stock[1-5]0|stock[1-3]1|rate[0-6]|mark[0-2]|quote[0-2][0-2])\.png", name)
    )


class Repository(unittest.TestCase):
    def test_policy(self):
        for path in ["keys/UPLOAD.P12", "x.jks", "upload.dpapi", ".env.ts",
                     ".dev.vars", "data/feed.rs", "history.csv", "bundle.aab",
                     "secret.json", "apps/mobile/assets/other.png"]:
            self.assertFalse(allowed(path), path)

    def test_index(self):
        raw = subprocess.check_output(["git", "ls-files", "-z"], cwd=ROOT)
        names = raw.decode().split("\0")[:-1]
        self.assertIn("Cargo.lock", names)
        for name in names:
            self.assertTrue(allowed(name), name)
            self.assertFalse((ROOT / name).is_symlink(), name)

    def test_app(self):
        app = json.loads((ROOT / "apps/mobile/app.json").read_text(encoding="utf8"))
        self.assertEqual(app["app"]["id"], "com.youthfinlab.mobile")
        self.assertEqual(set(app["host"]), {"android", "ios"})
        self.assertEqual(app["rust"]["module"]["package"], "youthfinlab-data")

    def test_sdk(self):
        for file in ["README.md", "apps/mobile/ios/host.py",
                     ".github/workflows/exact-ios.yml", ".github/workflows/test.yml"]:
            self.assertIn(REV, (ROOT / file).read_text(encoding="utf8"))

    def test_graph(self):
        log = (ROOT / "STATUS.md").read_text(encoding="utf8")
        for node in ["P1-engine", "P1-mobile", "P1-CI"]:
            self.assertIn(node, log)
        for member in ["apps/mobile/rust", "apps/server", "crates/game-engine"]:
            self.assertIn(member, (ROOT / "Cargo.toml").read_text())
            self.assertTrue((ROOT / member / "Cargo.toml").is_file())


if __name__ == "__main__":
    unittest.main()
