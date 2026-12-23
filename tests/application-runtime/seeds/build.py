"""Rebuild the signed Seeds fixture in an isolated copy of the public guest kit."""
import argparse
import hashlib
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
KIT = HERE.parents[2] / "applications/guest-kit"
PACKAGE = HERE / "seeds.tnapp"


def build(kit):
    shutil.copytree(KIT, kit, ignore=shutil.ignore_patterns("target", "fixtures"))
    # Reuse a locked cdylib target. Replace its entire source before compiling.
    shutil.copyfile(HERE / "lib.rs", kit / "panels/src/lib.rs")
    target = kit / "target"
    subprocess.run(["./build.sh", "panels"], cwd=kit, check=True,
                   env={**os.environ, "CARGO_TARGET_DIR": str(target)})
    package = runpy.run_path(str(kit / "sign.py"))["package"]
    return package((target / "panels.wasm").read_bytes(), "Seeds",
                   interface="tn:host-trial@0.12.0", world="sandbox", state="private-1",
                   release="1.0", features=[], optional=[], offers=[])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--update", action="store_true", help="replace the checked-in package")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        data = build(Path(tmp) / "guest-kit")
    if args.update:
        PACKAGE.write_bytes(data)
    if PACKAGE.read_bytes() != data:
        raise SystemExit("Seeds package differs from the checked-in bytes")
    print(hashlib.sha256(data).hexdigest(), PACKAGE.name)
