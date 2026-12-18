"""Run the Rust simulator in separate processes with an isolated save directory."""
from pathlib import Path
import os
import subprocess
import tempfile
import unittest


@unittest.skipUnless(os.environ.get("TIMELINE_BIN"), "set TIMELINE_BIN to the compiled example")
class Timeline(unittest.TestCase):
    def test_resume_and_corruption(self):
        binary = Path(os.environ["TIMELINE_BIN"]).resolve()
        with tempfile.TemporaryDirectory() as tmp:
            def play(market, actions, check=True):
                return subprocess.run([binary, market], cwd=tmp, input=actions, text=True,
                                      capture_output=True, check=check, timeout=15)

            for market, assets in [("krw", 87800), ("usd", 8780)]:
                first = play(market, "sell A 1\nbuy A 4\nbuy B 3\nnext\nquit\n")
                self.assertIn("Holdings", first.stdout)
                self.assertIn("20240308", first.stdout)
                self.assertNotIn("20240311", first.stdout)
                final = play(market, "next\nnext\nsell A 2\nnext\nnext\n")
                self.assertIn(f"assets: {assets},", final.stdout)
                self.assertIn("종료", final.stdout)
                path = Path(tmp, f"practice-{market}.save")
                path.write_bytes(b"broken")
                self.assertNotEqual(play(market, "next\n", False).returncode, 0)
                self.assertEqual(path.read_bytes(), b"broken")
