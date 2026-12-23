"""Build a modified guest from a temporary copy of only the application workspaces."""
import os
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[3]


def copy_sources(work):
    for name in ("applications", "guest-kit"):
        shutil.copytree(ROOT / name, work / name,
                        ignore=shutil.ignore_patterns("target", "fixtures", "__pycache__"))
    return work / "applications"


def component(applications, name):
    target = applications / "target"
    subprocess.run([applications / "build.sh", name], cwd=applications, check=True,
                   env={**os.environ, "CARGO_TARGET_DIR": str(target)})
    return (target / (name + ".wasm")).read_bytes()
