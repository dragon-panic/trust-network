"""Export two independently buildable editors with the standalone guest kit."""
import argparse
import hashlib
from pathlib import Path
import shutil
import subprocess

APPLICATIONS = Path(__file__).resolve().parent


def export(dest):
    dest.mkdir()
    shutil.copytree(APPLICATIONS.parent / "guest-kit", dest / "guest-kit",
                    ignore=shutil.ignore_patterns("target", "__pycache__"))
    editors = dest / "applications"
    editors.mkdir()
    for project in ("crop", "square"):
        shutil.copytree(APPLICATIONS / project, editors / project)
    for name in ("Cargo.lock", "build.sh"):
        shutil.copy(APPLICATIONS / name, editors / name)
    # Select only these two workspace members, preserving the dependency versions.
    manifest = (APPLICATIONS / "Cargo.toml").read_text()
    (editors / "Cargo.toml").write_text(
        '[workspace]\nmembers = ["crop", "square"]\n' + manifest[manifest.index("resolver ="):])
    subprocess.run(["cargo", "metadata", "--offline", "--filter-platform",
                    "wasm32-unknown-unknown", "--format-version", "1"],
                   cwd=editors, stdout=subprocess.DEVNULL, check=True)
    shutil.copyfile(APPLICATIONS / "photo-kit.md", dest / "README.md")
    with (dest / "SHA256SUMS").open("w") as checks:
        for name in ("crop-previous.wasm", "crop.wasm", "square.wasm"):
            data = (APPLICATIONS / "fixtures" / name).read_bytes()
            print(hashlib.sha256(data).hexdigest(), " target/" + name, file=checks)
    script = dest / "build.sh"
    script.write_text('''#!/bin/sh
set -eu
cd "$(dirname "$0")"
export CARGO_TARGET_DIR="$PWD/target"
exec applications/build.sh crop-previous crop square
''')
    script.chmod(0o755)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    export(parser.parse_args().directory)
