"""Make a disposable test package using the reviewed build and test key."""
import os
from pathlib import Path
import shutil
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(ROOT / "tests/fixtures/applications"))
from build import component, copy_sources
from sign import package

if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        apps = copy_sources(Path(tmp))
        shutil.copyfile(HERE / "tiles.rs", apps / "panels/src/lib.rs")
        os.environ["CARGO_PROFILE_RELEASE_OPT_LEVEL"] = "3"
        guest = package(component(apps, "panels"), "Tiles", interface="tn:host@1.0.0",
                        world="sandbox", state="private-1", release="1.0", features=[],
                        optional=[], offers=[])
        path = ROOT / "target/graphics/tiles.tnapp"
        path.parent.mkdir(exist_ok=True)
        path.write_bytes(guest)
