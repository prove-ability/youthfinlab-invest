"""Secret-free Mac verification. Never submits a build or imports credentials."""
import argparse
import datetime
import shutil
import json
import plistlib
import re
import struct
import subprocess
import sys
import tempfile
import zlib
from pathlib import Path

import host


def capture(*args):
    return subprocess.check_output(args, text=True).strip()


def choose(devices):
    candidates = []
    for runtime, items in devices.items():
        match = re.fullmatch(r"com.apple.CoreSimulator.SimRuntime.iOS-([0-9-]+)", runtime)
        if not match:
            continue
        for item in items:
            model = item.get("deviceTypeIdentifier", "")
            if item.get("isAvailable") and re.search(r"\.iPhone-\d+-Pro-Max$", model):
                candidates.append((tuple(map(int, match[1].split("-"))), runtime, model))
    if not candidates:
        raise RuntimeError("Install an iOS simulator runtime with a Pro Max device")
    return max(candidates)[1:]


def simulator(out):
    devices = json.loads(capture("xcrun", "simctl", "list", "devices", "available", "-j"))
    runtime, model = choose(devices["devices"])
    udid = capture("xcrun", "simctl", "create", "YouthFinLab-CI", model, runtime)
    print("Testing", runtime, model, flush=True)
    try:
        host.run([sys.executable, "-B", "ios/host.py", "simulator", "--out", out,
                  "--udid", udid])
        print("Simulator launched and three home marks verified")
    finally:
        host.run(["xcrun", "simctl", "delete", udid])


def icon():
    # Opaque RGB, matching the three ascending bars in app.contract.
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    blue = bytes((49, 79, 202))
    rows = bytearray()
    for y in range(1024):
        row = bytearray(blue * 1024)
        for x, top in [(176, 505), (432, 342), (688, 179)]:
            if top <= y < 845:
                d = max(top + 80 - y, y - 764, 0)
                half = int((6400 - d*d)**0.5)
                row[3*(x+80-half):3*(x+80+half)] = bytes([255]) * (half*6)
        rows.append(0)
        rows.extend(row)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 1024,1024,8,2,0,0,0))
            + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))


def metadata(info, version, build, sdk):
    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version):
        raise ValueError("invalid marketing version")
    if not re.fullmatch(r"[1-9][0-9]{0,3}(?:\.[0-9]{1,2}){0,2}", build):
        raise ValueError("invalid build number")
    if int(sdk.split(".")[0]) < 26:
        raise ValueError("iOS SDK 26 or newer required")
    if info["CFBundleIdentifier"] != "com.youthfinlab.mobile":
        raise ValueError("wrong app identity")
    info.update(CFBundleShortVersionString=version, CFBundleVersion=build,
                CFBundleSupportedPlatforms=["iPhoneOS"], DTPlatformName="iphoneos",
                DTPlatformVersion=sdk, DTSDKName="iphoneos"+sdk, UIDeviceFamily=[1])


def privacy_manifest():
    # Exact ImageDiskCache checks its own files, ImageLoader times retry intervals.
    return dict(NSPrivacyTracking=False, NSPrivacyTrackingDomains=[],
                NSPrivacyCollectedDataTypes=[], NSPrivacyAccessedAPITypes=[
                    dict(NSPrivacyAccessedAPIType="NSPrivacyAccessedAPICategory" + category,
                         NSPrivacyAccessedAPITypeReasons=[reason])
                    for category, reason in (("FileTimestamp", "C617.1"),
                                             ("SystemBootTime", "35F9.1"))])


def archive(bundle):
    """Make a local, unsigned Xcode archive. No Apple account or upload step."""
    info = plistlib.loads((bundle / "Info.plist").read_bytes())
    dest = bundle.with_suffix(".xcarchive")
    if dest.exists():
        raise FileExistsError(dest)
    properties = {key: info[key] for key in
                  ("CFBundleIdentifier", "CFBundleShortVersionString", "CFBundleVersion")}
    properties.update(ApplicationPath="Applications/" + bundle.name, Architectures=["arm64"])
    summary = dict(ArchiveVersion=2, Name="YouthFinLab", SchemeName="YouthFinLab",
                   CreationDate=datetime.datetime.now(datetime.timezone.utc).replace(tzinfo=None),
                   ApplicationProperties=properties)
    with tempfile.TemporaryDirectory(dir=bundle.parent) as tmp:
        staged = Path(tmp) / dest.name
        shutil.copytree(bundle, staged / "Products" / properties["ApplicationPath"], symlinks=True)
        (staged / "Info.plist").write_bytes(plistlib.dumps(summary))
        staged.rename(dest)
    return dest


def verify_arm64(binary):
    host.run(["xcrun", "lipo", binary, "-verify_arch", "arm64"])


def prepare(bundle, version, build):
    plist = bundle / "Info.plist"
    info = plistlib.loads(plist.read_bytes())
    sdk = capture("xcrun", "--sdk", "iphoneos", "--show-sdk-version")
    metadata(info, version, build, sdk)
    sdk_build = capture("xcrun", "--sdk", "iphoneos", "--show-sdk-build-version")
    xcode = capture("xcodebuild", "-version").split()
    parts = xcode[1].split(".") + ["0","0"]
    info.update(DTSDKBuild=sdk_build, DTPlatformBuild=sdk_build,
                DTXcode=f"{int(parts[0]):02d}{parts[1]}{parts[2]}", DTXcodeBuild=xcode[-1])
    with tempfile.TemporaryDirectory() as tmp:
        catalog = Path(tmp) / "Assets.xcassets"
        icons = catalog / "AppIcon.appiconset"
        icons.mkdir(parents=True)
        (icons / "Icon.png").write_bytes(icon())
        (icons / "Contents.json").write_text(json.dumps({
            "images":[dict(filename="Icon.png", idiom="universal", platform="ios", size="1024x1024")],
            "info":dict(author="xcode",version=1)}))
        partial = Path(tmp) / "icons.plist"
        host.run(["xcrun","actool","--app-icon","AppIcon","--platform","iphoneos",
                  "--target-device","iphone","--minimum-deployment-target",info["MinimumOSVersion"],
                  "--compile",bundle,"--output-partial-info-plist",partial,catalog])
        info.update(plistlib.loads(partial.read_bytes()))
    if not (bundle / "Assets.car").is_file() or "CFBundleIcons" not in info:
        raise RuntimeError("missing icon catalog")
    plist.write_bytes(plistlib.dumps(info))
    privacy = bundle / "PrivacyInfo.xcprivacy"
    if privacy.exists():
        raise ValueError("Review SDK privacy declarations before merging")
    privacy.write_bytes(plistlib.dumps(privacy_manifest()))
    host.run(["plutil", "-lint", plist, privacy])
    verify_arm64(bundle / info["CFBundleExecutable"])
    print("Unsigned device candidate", info["CFBundleIdentifier"],version,build, sdk)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("target",choices=["simulator","device"])
    parser.add_argument("--version",default="1.0.0")
    parser.add_argument("--build",default="1")
    opts = parser.parse_args()
    out = host.APP / ".exact" / opts.target / "YouthFinLab.app"
    if opts.target == "simulator":
        simulator(out)
    else:
        host.run([sys.executable, "-B", "ios/host.py","device","--out",out])
        prepare(out, opts.version, opts.build)
        print("Unsigned archive", archive(out))


if __name__ == "__main__":
    main()
