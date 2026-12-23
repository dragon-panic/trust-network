"""Build a distinct reviewed editor from a standalone copy of the kit."""
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "applications/guest-kit"))
from desktop_packages import EDITOR
from sign import package


def build():
    with tempfile.TemporaryDirectory() as tmp:
        kit = Path(tmp) / "guest-kit"
        shutil.copytree(ROOT / "applications/guest-kit", kit, ignore=shutil.ignore_patterns("target"))
        source = kit / "desktop/src/lib.rs"
        text = source.read_text()
        # Letter uses a different draft label and an explicit line count.
        label = 'label: "Text".into(),'
        assert text.count(label) == 1
        source.write_text(text.replace(label, 'label: format!("Letter ({} lines)", text.lines().count()),'))
        subprocess.run([kit / "build.sh", "notes"], cwd=tmp, check=True,
                       env={**os.environ, "CARGO_TARGET_DIR": str(kit / "target")})
        return package((kit / "target/notes.wasm").read_bytes(), "Letter",
                       interface="tn:host-trial@0.12.0", world="sandbox", state="private-1",
                       release="1.0.0", features=[], optional=["text"], permissions=EDITOR,
                       offers=[["create", None, "text/plain"], ["edit", "text/plain", "text/plain"]])


if __name__ == "__main__":
    data = build()
    print("Letter package", hashlib.sha256(data).hexdigest())
    fixture = Path(__file__).with_name("letter.tnapp")
    if sys.argv[1:] == ["--update"]:
        fixture.write_bytes(data)
    assert fixture.read_bytes() == data
