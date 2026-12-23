"""Offline trial of the decoder, SDL virtual devices and both terminal paths."""
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
OUT = ROOT / "target/tn-media"
sys.path.insert(0, str(ROOT / "runtime/tn-app/linux"))
import install


if __name__ == "__main__":
    if "TN_APP_BIN" not in os.environ:
        media = install.LINUX / "media"
        desktop = OUT / "desktop"
        install.cargo(desktop, media, "--bin", "tn-decode")
        install.cargo(desktop, media, "--bin", "tn-present", "--features", "display",
                      pins={"TN_DECODER_SHA256": install.sha256(desktop / "release/tn-decode")})
        install.cargo(OUT / "compare", media, "--features", "compare")
        install.seed_inventory(install.build(OUT, playback="headless"))
        # The malformed-output checks substitute a script for the decoder.
        install.cargo(OUT / "faults", media, "--features", "headless,test-helpers")
    for script in ["verify.py", "presentation.py"]:
        subprocess.run([sys.executable, HERE / script], check=True, cwd=ROOT, timeout=120)
    subprocess.run([sys.executable, HERE / "desktop.py", OUT / "release"], check=True,
                   cwd=ROOT, timeout=90)
