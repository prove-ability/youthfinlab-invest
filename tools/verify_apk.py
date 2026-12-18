"""Check the Android package and run Rust parity against its actual Ibex carrier."""
import argparse
import os
from pathlib import Path
import re
import subprocess
import tempfile
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]


def inspect(package, badging):
    if not re.search(r"^package: name='com\.youthfinlab\.mobile' ", badging, re.M):
        raise ValueError("Unexpected Android application ID")
    names = package.namelist()
    if not any(n.startswith("lib/arm64-v8a/") and n.endswith(".so") for n in names):
        raise ValueError("Missing arm64 library")
    # Detect accidental packaging with the stock session-only Exact carrier.
    lib = "lib/arm64-v8a/libexact_android.so"
    binary = package.read(lib) if names.count(lib) == 1 else b""
    if not all(marker in binary for marker in (b"invest-practice-v1.save", b"invest-weekly-v1")):
        raise ValueError("Missing mobile Rust save bridge")
    if names.count("assets/app.ibc") != 1 or not package.getinfo("assets/app.ibc").file_size:
        raise ValueError("Expected one nonempty app.ibc")
    return package.read("assets/app.ibc")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("apk", type=Path)
    args = parser.parse_args()
    apk = args.apk.resolve()
    subprocess.run(["apksigner", "verify", str(apk)], check=True)
    badging = subprocess.check_output(["aapt2", "dump", "badging", str(apk)], text=True)
    with ZipFile(apk) as package, tempfile.TemporaryDirectory() as directory:
        ibc = Path(directory) / "app.ibc"
        ibc.write_bytes(inspect(package, badging))
        subprocess.run(["cargo", "test", "--locked", "-p", "youthfinlab-data",
                        "--test", "mobile_parity"], cwd=ROOT, check=True,
                       env={**os.environ, "YFL_IBC": str(ibc)})


if __name__ == "__main__":
    main()
