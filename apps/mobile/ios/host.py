"""Build YouthFinLab's standalone Exact Apple Core host. Python 3.9+."""
import argparse
import json
import hashlib
import os
from pathlib import Path
import plistlib
import shutil
import subprocess
import tempfile
import sys
import time

APP = Path(__file__).resolve().parents[1]
SDK = APP.parents[2] / "work" / "exact"
REV = "85165bccea6c3f0641b45168215ca7f9f8ae5ff4"
CARGO = ["cargo", "+1.100.1"]
MANIFEST = ["--manifest-path", str(APP / "rust/Cargo.toml"), "--locked"]
IMAGES = {f"story{c}{t}.png" for c in range(4) for t in range(7)} | {f"badge{i}.png" for i in range(3)} | {f"stock{day}{s}.png" for day in range(1, 6) for s in range(2) if s == 0 or day <= 3} | {f"rate{i}.png" for i in range(7)} | {f"mark{i}.png" for i in range(3)} | {
    f"quote{day}{stock}.png" for day in range(3) for stock in range(3)
}


def run(args, cwd=APP, **kwargs):
    return subprocess.run(args, cwd=cwd, check=True, **kwargs)


def prepare(app, stage):
    stage.mkdir()
    manifest = json.loads((app / "app.json").read_text(encoding="utf-8"))
    # Core admits one call provider. Rust generates the Ibex carrier off-device.
    if manifest.pop("rust")["module"]["package"] != "youthfinlab-data":
        raise ValueError("unexpected data provider")
    (stage / "app.json").write_text(json.dumps(manifest), encoding="utf-8")
    shutil.copyfile(app / "app.contract", stage / "app.contract")
    (stage / "assets").mkdir()
    for name in sorted(IMAGES):
        shutil.copyfile(app / "assets" / name, stage / "assets" / name)
    return manifest["app"]


def parity(ibc):
    run(CARGO + ["test", *MANIFEST, "--test", "mobile_parity"],
        env={**os.environ, "YFL_IBC": str(ibc.resolve())})


def apple_args(target, stage):
    if target not in ("simulator", "device"):
        raise ValueError(target)
    flags = ["--manifest-id"] if target == "simulator" else []
    return [*CARGO, "run", "--locked", "-p", "exact-apple-tool", "--",
            "build", target, "core", *flags, "--app", str(stage / "app.contract")]


def verify_payload(bundle, stage):
    if not (bundle / "hello.plan").read_bytes():
        raise ValueError("empty Exact plan")
    for rel in ["app.ibc", *(f"assets/{name}" for name in sorted(IMAGES))]:
        actual = (bundle / rel).read_bytes()
        if not actual or actual != (stage / rel).read_bytes():
            raise ValueError(f"stale or empty {rel}")


def configure_identity(bundle, target, app):
    plist = bundle / "Info.plist"
    info = plistlib.loads(plist.read_bytes())
    if info["CFBundleExecutable"] != "Hello" or not (bundle / "Hello").is_file():
        raise ValueError("missing Exact executable")
    if target == "simulator" and info["CFBundleIdentifier"] != app["id"]:
        raise ValueError("unexpected simulator identity")
    # The device tool emits an unsigned skeleton with a generated identifier.
    info.update(CFBundleIdentifier=app["id"], CFBundleDisplayName=app["name"],
                CFBundleName=app["name"])
    plist.write_bytes(plistlib.dumps(info))


def guard_ios_colours(path):
    # Exact's scene/build.rs excludes ColourRole on iOS. Neither terminal drawing
    # nor canvas drawing is linked for this game's Apple Core plan.
    data = path.read_bytes().replace(b"\r\n", b"\n")
    if hashlib.sha256(data).hexdigest() != "5876496ba7dc4f27f30c906faba5db579c75fc1a18fb6ce938953bfefb8c21e0":
        raise ValueError("review Exact iOS colour guard against the new SDK")
    for indent, name in [(b"", b"fn contrast_ink("), (b"    ", b"pub fn neutral_role(")]:
        data = data.replace(indent + name, indent + b'#[cfg(not(target_os = "ios"))]\n' + indent + name)
    path.write_bytes(data)


def build(target, stage, identity, destination, udid, sdk=SDK):
    if destination.exists():
        raise FileExistsError(destination)
    try:
        result = run(apple_args(target, stage), cwd=sdk, stdout=subprocess.PIPE, text=True)
    except subprocess.CalledProcessError as error:
        print(error.stdout, file=sys.stderr)
        raise
    product = json.loads(result.stdout)["result"]
    source = sdk / product["bundle"]
    verify_payload(source, stage)
    parity(source / "app.ibc")
    destination.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=destination.parent) as tmp:
        bundle = Path(tmp) / destination.name
        shutil.copytree(source, bundle, symlinks=True)
        configure_identity(bundle, target, identity)
        if target == "simulator":
            run(["codesign", "--force", "--sign", "-", bundle])
            run(["codesign", "--verify", "--strict", bundle])
        verify_payload(bundle, stage)
        bundle.rename(destination)
    if udid:
        run(["xcrun", "simctl", "bootstatus", udid, "-b"])
        run(["xcrun", "simctl", "install", udid, destination])
        run(["xcrun", "simctl", "launch", "--terminate-running-process", udid, identity["id"]])
        screenshot = destination.with_suffix(".home.png")
        for attempt in range(5):
            time.sleep(1)
            run(["xcrun", "simctl", "io", udid, "screenshot", "--type=png", screenshot])
            try:
                run(CARGO + ["run", *MANIFEST, "--example", "check_home", "--", screenshot])
                break
            except subprocess.CalledProcessError:
                if attempt == 4:
                    raise
    print(destination, "unsigned" if target == "device" else "simulator")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("target", choices=("check", "simulator", "device"))
    parser.add_argument("--out", type=Path)
    parser.add_argument("--udid", help="install and launch on this simulator")
    args = parser.parse_args()
    if args.udid and args.target != "simulator":
        parser.error("--udid is simulator-only")
    if args.target != "check":
        if not args.out or args.out.suffix != ".app":
            parser.error("supply a fresh --out YouthFinLab.app")
        rev = run(["git", "rev-parse", "HEAD"], cwd=SDK, stdout=subprocess.PIPE, text=True)
        if rev.stdout.strip() != REV:
            parser.error("Exact revision mismatch")
        # Exact's native core archive uses cargo --offline. Its iOS-only dependencies
        # are not necessarily present after compiling the macOS host tool.
        triple = "aarch64-apple-ios-sim" if args.target == "simulator" else "aarch64-apple-ios"
        run([*CARGO, "fetch", "--locked", "--target", triple,
             "--target", "aarch64-apple-darwin"], cwd=SDK)
    run([sys.executable, "-B", "-m", "unittest", "discover", "-s", "ios"])
    clean_env = os.environ.copy()
    clean_env.pop("YFL_IBC", None)
    run(CARGO + ["test", *MANIFEST, "--all-targets"], env=clean_env)
    with tempfile.TemporaryDirectory() as tmp:
        stage = Path(tmp) / "youthfinlab"
        identity = prepare(APP, stage)
        ibc = stage / "app.ibc"
        run(CARGO + ["run", *MANIFEST, "--example", "package", "--", "--emit-ibc", ibc])
        parity(ibc)
        if args.target != "check":
            # Patch an isolated checkout, never the shared SDK or the Android build.
            sdk = Path(tmp) / "exact"
            run(["git", "clone", "--quiet", "--shared", "--no-checkout", SDK, sdk])
            run(["git", "checkout", "--quiet", "--detach", REV], cwd=sdk)
            import native
            native.install(sdk)
            guard_ios_colours(sdk / "engine/core-engine/src/terminal_companion.rs")
            build(args.target, stage, identity, args.out.resolve(), args.udid, sdk)


if __name__ == "__main__":
    main()
