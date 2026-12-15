"""Exercise the signed Files and Viewer releases over local IPC."""
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
BIN = ROOT / "target/debug"
sys.path.insert(0, str(HERE.parent / "network"))
from local import require_offline
from files_trial import trial


def build():
    for manifest, package, features in [(ROOT, "tn-app", "files"),
                                        (HERE, "tn-worker", "restricted"),
                                        (HERE / "media", "tn-decode", "headless")]:
        subprocess.run(["cargo", "build", "--offline", "--locked", "--manifest-path",
                        manifest / "Cargo.toml", "--target-dir", BIN.parent,
                        "-p", package, "--features", features,
                        *(["--release"] if package == "tn-worker" else [])], check=True)
    shutil.copy(BIN.parent / "release/tn-worker", BIN / "tn-worker")


if __name__ == "__main__":
    require_offline()
    build()
    with tempfile.TemporaryDirectory() as folder:
        trial(Path(folder), BIN, HERE)
