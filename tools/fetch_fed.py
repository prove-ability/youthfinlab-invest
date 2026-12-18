"""Rebuild the pinned local KRW/USD history. Only Rust parses and validates prices."""
from pathlib import Path
import subprocess
import tempfile


ROOT = Path(__file__).resolve().parents[1]
BASE = "https://www.federalreserve.gov/releases/h10/hist/"


def main():
    folder = ROOT / "data"
    folder.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=folder) as tmp:
        for suffix, output in [("89", "fed89"), ("96", "fed96"), ("00", "fed")]:
            subprocess.run(["curl", "--fail", "--silent", "--show-error", "--location",
                            "--proto", "=https", "--max-time", "45", "--max-filesize", "4000000",
                            "--output", str(Path(tmp) / (output + ".html")),
                            BASE + f"dat{suffix}_ko.htm"], check=True)
        dest = Path(tmp) / "fed.bin"
        subprocess.run(["cargo", "run", "--locked", "-p", "game-engine", "--example",
                        "import_fed", "--", tmp, str(dest)], cwd=ROOT, check=True)
        dest.replace(folder / "fed.bin")


if __name__ == "__main__":
    main()
