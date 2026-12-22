"""Local services and restricted packages. Run only with the installed IPC launcher."""
from pathlib import Path
import os
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
BIN = ROOT / "target/debug"
sys.path.insert(0, str(HERE.parent / "network"))
from local import Installation, require_offline
from files_trial import serve
sys.path.insert(0, str(ROOT / "applications/tn-app/linux"))
import install


def run_features(flag, *features):
    require_offline()
    env = {**os.environ, flag: "1"}
    if "TN_APP_BIN" in env:
        runner = [Path(env["TN_APP_BIN"]) / "spec"]
    else:
        _, pins = install.build(BIN.parent, debug=True)
        env.update(pins)
        runner = ["cargo", "test", "--locked", "--offline", "--test", "spec", "--"]
    for feature in features:
        subprocess.run([*runner, "--input", f"features/applications/{feature}.feature"],
                       env=env, check=True)
