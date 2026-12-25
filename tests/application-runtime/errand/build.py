"""Reproduce the unsigned Errand component with only a copy of the guest kit."""
from hashlib import sha256
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent


def check():
    with tempfile.TemporaryDirectory() as directory:
        kit = Path(directory) / "guest-kit"
        shutil.copytree(HERE.parents[2] / "guest-kit", kit,
                        ignore=shutil.ignore_patterns("target", "__pycache__"))
        target = kit / "target"
        env = dict(os.environ, CARGO_TARGET_DIR=str(target))
        subprocess.run(["cargo", "test", "--locked", "--offline", "-p", "tn-hello",
                        "--example", "errand"], cwd=kit, env=env, check=True)
        subprocess.run(["./build.sh", "errand"], cwd=kit, env=env, check=True)
        data = (target / "errand.wasm").read_bytes()
        if data != (HERE / "errand.wasm").read_bytes():
            raise SystemExit("Errand differs from its frozen fixture")
        print(sha256(data).hexdigest(), "errand.wasm")


if __name__ == "__main__":
    check()
