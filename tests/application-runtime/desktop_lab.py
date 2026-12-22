"""Local services and restricted packages. Run only with the installed IPC launcher."""
from pathlib import Path
import os
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tests/fixtures"))
from participants import Installation, require_offline

if "TN_APP_BIN" not in os.environ:
    raise SystemExit("Run this check with tn-ipc-test apps")
BIN = Path(os.environ["TN_APP_BIN"])
PACKAGES = ROOT / "applications/guest-kit/fixtures"


def run_features(flag, *features):
    require_offline()
    env = {**os.environ, flag: "1"}
    for feature in features:
        subprocess.run([BIN / "spec", "--input", f"features/applications/{feature}.feature"],
                       env=env, check=True)
