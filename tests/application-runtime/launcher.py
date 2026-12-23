"""Reproduce the localized navigation fixture from the kit's Shortcuts example."""
from hashlib import sha256
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
KIT = ROOT / "applications/guest-kit"
sys.path.insert(0, str(KIT))
from sign import package


def build():
    with tempfile.TemporaryDirectory() as tmp:
        kit = Path(tmp) / "guest-kit"
        shutil.copytree(KIT, kit, ignore=shutil.ignore_patterns("target", "fixtures"))
        source = kit / "desktop/src/shortcuts.rs"
        text = source.read_text()
        # Reverse the shortcuts. Both raw captions are deliberately identical.
        old = 'controls.push(Control::Button((key, format!("Go to {name}"))));'
        new = '''messages.push(Message {
                index: n as u32,
                key: "shortcut.open".into(),
                arguments: vec![Argument {
                    name: "app".into(),
                    value: ArgumentValue::Text(name.into()),
                }],
            });
            controls.push(Control::Button((key, "Open".into())));'''
        assert all(text.count(part) == 1 for part in (
            old, ".lines()", "let mut controls", "messages: Vec::new(),"))
        source.write_text(text.replace(".lines()", ".lines().rev()")
                          .replace("let mut controls", "let mut messages = vec![]; let mut controls")
                          .replace("messages: Vec::new(),", "messages,").replace(old, new))
        target = kit / "target"
        subprocess.run([kit / "build.sh", "shortcuts"], cwd=kit, check=True,
                       env={**os.environ, "CARGO_TARGET_DIR": str(target)})
        entry = dict(key="shortcut.open", context="Open the application named by the host",
                     example=[dict(name="app", value=dict(Text="Notes"))], required=True,
                     other="Go to {app}")
        return package((target / "shortcuts.wasm").read_bytes(), "Launcher",
                       interface="tn:host-trial@0.12.0", world="sandbox", state="private-1",
                       release="1.0", features=["navigation"], optional=[], offers=[],
                       inventory=dict(language="en", version=1, entries=[entry]))


if __name__ == "__main__":
    data = build()
    fixture = Path(__file__).with_suffix(".tnapp")
    if sys.argv[1:] == ["--update"]:
        fixture.write_bytes(data)
    assert fixture.read_bytes() == data
    print(sha256(data).hexdigest(), fixture.name)
