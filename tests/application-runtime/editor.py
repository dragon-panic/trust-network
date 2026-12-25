"""Build a distinct reviewed editor from an independent copy of Notes."""
import hashlib
from pathlib import Path
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tests/fixtures/applications"))
from build import component, copy_sources
from desktop_packages import EDITOR
from sign import package


def build():
    with tempfile.TemporaryDirectory() as tmp:
        applications = copy_sources(Path(tmp))
        source = applications / "notes/src/lib.rs"
        text = source.read_text()
        # Letter uses a different draft label and an explicit line count.
        label = 'label: "Text".into(),'
        assert text.count(label) == 1
        source.write_text(text.replace(label, 'label: format!("Letter ({} lines)", self.text.lines().count()),'))
        return package(component(applications, "notes"), "Letter",
                       interface="tn:host@1.0.0", world="sandbox", state="private-1",
                       release="1.0.1", sequence=2, features=[], optional=["text"], permissions=EDITOR,
                       offers=[["create", None, "text/plain"], ["edit", "text/plain", "text/plain"]])


if __name__ == "__main__":
    data = build()
    print("Letter package", hashlib.sha256(data).hexdigest())
    fixture = Path(__file__).with_name("letter.tnapp")
    if sys.argv[1:] == ["--update"]:
        fixture.write_bytes(data)
    assert fixture.read_bytes() == data
