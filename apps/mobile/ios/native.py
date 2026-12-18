"""Install a YouthFinLab-only resource in a disposable Exact checkout."""
from pathlib import Path
import shutil
import subprocess

APP = Path(__file__).resolve().parents[1]


def replace(path, marker, value):
    text = path.read_text(encoding="utf-8")
    if text.count(marker) != 1:
        raise ValueError(f"unexpected Exact source at {path.name}")
    path.write_text(text.replace(marker, value), encoding="utf-8")


def install(sdk):
    sdk = sdk.resolve()
    if sdk == (APP.parents[2] / "work/exact").resolve():
        raise ValueError("use a disposable SDK copy")
    carrier = sdk / "js/ibex/src/carrier.rs"
    manifest = sdk / "js/ibex/Cargo.toml"
    src = carrier.parent
    engine = APP.parents[1] / "crates/game-engine"
    dest = sdk / "invest-engine"
    dest.mkdir()
    shutil.copytree(engine / "src", dest / "src")
    shutil.copyfile(engine / "Cargo.toml", dest / "Cargo.toml")
    replace(manifest, "[dependencies]", '[dependencies]\ngame-engine = { path = "../../invest-engine" }')
    shutil.copyfile(APP / "rust/src/native.rs", src / "invest.rs")
    text = (APP / "rust/src/desk.rs").read_text(encoding="utf-8")
    (src / "desk.rs").write_text(text.replace("crate::game::", "game_engine::"), encoding="utf-8")
    modules = """
#[cfg(any(target_os="ios",target_os="android"))]
mod yfl {
    use exact_plan::Value;
    pub mod desk { include!("desk.rs"); }
    pub mod invest { include!("invest.rs"); }
}
"""
    for name in ["desk.rs", "invest.rs"]:
        p = src / name
        p.write_text(p.read_text(encoding="utf-8").replace("//!", "//"), encoding="utf-8")
    anchor = "        let replaced = self.engine.replace_retired_runtime();"
    bridge = """
        #[cfg(any(target_os="ios",target_os="android"))]
        if source_name == "scenario" {
            if let Some(result) = yfl::invest::weekly(yfl::invest::file().as_deref(), args_bytes) {
                return Ok((result, false));
            }
        }
        #[cfg(any(target_os="ios",target_os="android"))]
        if source_name == "desk" {
            let path = yfl::invest::file();
            if let Some(result) = yfl::invest::answer(path.as_deref(), args_bytes) {
                return Ok((result, false));
            }
        }
"""
    replace(carrier, anchor, bridge + anchor)
    with carrier.open("a", encoding="utf-8") as out:
        out.write(modules)
    activity = sdk / "android/hybrid/app/src/main/java/exact/android/ExactActivity.kt"
    marker = "        super.onCreate(savedInstanceState)"
    replace(activity, marker, marker + '\n        android.system.Os.setenv("YFL_FILES_DIR", filesDir.absolutePath, true)')
    import feedback
    feedback.install(sdk, replace)
    # Resolve the one local member using the dependencies already in the pinned lock.
    subprocess.run(["cargo", "+1.100.1", "update", "--offline", "-p", "exact-js-ibex"],
                   cwd=sdk, check=True)
