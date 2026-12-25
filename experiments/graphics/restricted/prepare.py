"""Build a separate WIT test component. Never modify the two signed graphics guests."""
import os
from pathlib import Path
import shutil
import sys
import tempfile

HERE = Path(__file__).resolve().parent
GRAPHICS = HERE.parent
ROOT = GRAPHICS.parents[1]
TARGET = ROOT / "target/graphics"
sys.path.insert(0, str(ROOT / "tests/fixtures/applications"))
from build import component, copy_sources
from sign import package


def guest(work):
    apps = copy_sources(work)
    src = apps / "panels/src"
    shutil.copyfile(HERE / "guest.rs", src / "lib.rs")
    # std and wit-bindgen supply the entry point and panic handler.
    game = (GRAPHICS / "valley.rs").read_text().removeprefix("#![no_std]\n")
    (src / "valley.rs").write_text(game + "\npub use draw::buffer;\n")
    (src / "kit").mkdir()
    draw = (GRAPHICS / "kit/draw.rs").read_text()
    (src / "kit/draw.rs").write_text(draw.replace("#[panic_handler]", "#[cfg(any())]"))
    os.environ["CARGO_PROFILE_RELEASE_OPT_LEVEL"] = "3"
    return package(component(apps, "panels"), "Valley", interface="tn:host@1.0.0",
                   world="sandbox", state="private-1", release="1.0", features=[],
                   optional=[], offers=[])


if __name__ == "__main__":
    TARGET.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        (TARGET / "workload.tnapp").write_bytes(guest(Path(tmp)))
