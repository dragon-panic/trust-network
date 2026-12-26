"""Build each side with only its own sources and the shared guest interface."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]


def copy(work, paths):
    for name in paths:
        source = ROOT / name
        target = work / name
        target.parent.mkdir(parents=True, exist_ok=True)
        if source.is_dir():
            shutil.copytree(source, target, ignore=shutil.ignore_patterns("target", "__pycache__"))
        else:
            shutil.copyfile(source, target)


def native(work):
    # Cargo reads all members' manifests. The test package itself isn't built.
    copy(work, ("Cargo.toml", "Cargo.lock", "src", "crates", "services", "capabilities",
                "tools", "runtime", "tests/Cargo.toml", "tests/src/lib.rs", "guest-kit/wit-host"))
    for suffix in ("*.wasm", "*.tnapp"):
        if any(work.rglob(suffix)):
            raise SystemExit(f"unexpected application payload in native sources: {suffix}")
    # Even the starter list is optional for an empty installation.
    (work / "runtime/tn-app/linux/reviewed.json").unlink()
    destination = work / "bin"
    subprocess.run([sys.executable, "-B", "runtime/tn-app/linux/install.py", destination,
                    "--participant", "--empty"], cwd=work, check=True)
    if json.loads((destination / "admissions.json").read_bytes()) != [] or any(
            (destination / "packages").iterdir()):
        raise SystemExit("empty installation contains an approval or application")
    for name in ("tn", "tn-agent", "tn-app", "tn-worker", "tn-node"):
        if not os.access(destination / name, os.X_OK):
            raise SystemExit(f"missing native program: {name}")


def applications(work):
    copy(work, ("guest-kit",))
    subprocess.run(["guest-kit/build.sh"], cwd=work, check=True)
    copy(work, ("applications", "tests/fixtures/applications"))
    subprocess.run(["applications/rebuild-desktop.sh"], cwd=work, check=True)
    subprocess.run([sys.executable, "-B", "tests/fixtures/applications/inventory.py"],
                   cwd=work, check=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("side", choices=("native", "applications"))
    side = parser.parse_args().side
    target = ROOT / "target"
    target.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="separate-", dir=target) as directory:
        # Neither a shared Cargo target nor a previous build can supply missing files.
        os.environ.pop("CARGO_TARGET_DIR", None)
        (native if side == "native" else applications)(Path(directory))
    print(f"Verified independent {side} build")
