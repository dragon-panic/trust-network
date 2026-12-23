"""Rebuild the signed Seeds fixture in a standalone workspace."""
import argparse
import hashlib
from pathlib import Path
import shutil
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "tests/fixtures/applications"))
from build import component, copy_sources
from sign import package

PACKAGE = HERE / "seeds.tnapp"


def build(work):
    applications = copy_sources(work)
    # Reuse a locked cdylib target. Replace its entire source before compiling.
    shutil.copyfile(HERE / "lib.rs", applications / "panels/src/lib.rs")
    return package(component(applications, "panels"), "Seeds",
                   interface="tn:host-trial@0.12.0", world="sandbox", state="private-1",
                   release="1.0", features=[], optional=[], offers=[])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--update", action="store_true", help="replace the checked-in package")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        data = build(Path(tmp))
    if args.update:
        PACKAGE.write_bytes(data)
    if PACKAGE.read_bytes() != data:
        raise SystemExit("Seeds package differs from the checked-in bytes")
    print(hashlib.sha256(data).hexdigest(), PACKAGE.name)
