"""Offline trial of the decoder, SDL virtual devices and both terminal paths."""
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
OUT = ROOT / "target/tn-media"


def build(directory, package, features, target=OUT):
    command = ["cargo", "build", "--release", "--offline", "--locked",
               "--manifest-path", directory / "Cargo.toml", "-p", package,
               "--target-dir", target, "--features", features]
    subprocess.run(command, check=True, cwd=ROOT)


if __name__ == "__main__":
    build(HERE, "tn-decode", "display", OUT / "desktop")
    build(HERE, "tn-decode", "headless")
    build(HERE, "tn-decode", "compare", OUT / "compare")
    build(ROOT, "tn-app", "media")
    build(HERE.parent, "tn-worker", "restricted")
    for script in ["verify.py", "presentation.py", "host.py"]:
        subprocess.run([sys.executable, HERE / script], check=True, cwd=ROOT, timeout=120)
