"""Build a test APK from an isolated, pinned SDK checkout on Linux."""
import os
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "ios"))
import host
import native


def main():
    env = dict(os.environ, RUSTUP_TOOLCHAIN="1.100.1")
    env.pop("CARGO_TARGET_DIR", None)
    out = Path(sys.argv[1]).resolve()
    host.run(host.CARGO + ["run", "--manifest-path", "rust/Cargo.toml",
                           "--locked", "--example", "package"], env=env)
    with tempfile.TemporaryDirectory() as tmp:
        sdk = Path(tmp) / "exact"
        host.run(["git", "clone", "--quiet", "--shared", "--no-checkout", host.SDK, sdk])
        host.run(["git", "checkout", "--quiet", "--detach", host.REV], cwd=sdk)
        native.install(sdk)
        host.run(host.CARGO + ["build", "--locked", "--bin", "exact"], cwd=sdk, env=env)
        cli = sdk / "target/debug/exact"
        host.run([cli, "check", "--strict"], env=env)
        host.run([cli, "build", "android", "--profile", "app-drop", "--out", out], env=env)


if __name__ == "__main__":
    main()
