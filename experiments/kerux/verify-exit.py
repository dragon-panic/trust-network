"""Verify the short paid screening and its independent evidence inside tn-ipc-test."""
from pathlib import Path
import subprocess
import sys
import tempfile

here = Path(__file__).resolve().parent
subprocess.run(["cargo", "build", "--release", "--locked", "--offline",
                "-p", "trust-cli", "-p", "kerux"], check=True)
with tempfile.TemporaryDirectory() as work:
    subprocess.run([sys.executable, here / "kerux-exit.py", work], check=True)
    print((Path(work) / "report/reconciliation.json").read_text())
