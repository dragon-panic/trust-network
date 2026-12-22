"""Exercise the signed Files and Viewer releases over local IPC."""
from pathlib import Path
import os
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
BIN = ROOT / "target/debug"
sys.path.insert(0, str(HERE.parent / "network"))
from local import require_offline
from files_trial import trial
sys.path.insert(0, str(ROOT / "applications/tn-app/linux"))
import install


def build():
    _, pins = install.build(BIN.parent, playback="headless", debug=True)
    # The acceptance harness can rebuild tn-app while preparing other programs.
    os.environ.update(pins)


if __name__ == "__main__":
    require_offline()
    if "TN_APP_BIN" not in os.environ:
        build()
    with tempfile.TemporaryDirectory() as folder:
        trial(Path(folder), BIN, HERE)
