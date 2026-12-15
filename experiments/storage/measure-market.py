"""Run the paid market comparison in a private temporary directory."""
from pathlib import Path
import json
import runpy
import subprocess
import tempfile

subprocess.run(["cargo", "build", "--release", "--locked", "--offline", "-p", "trust-cli"], check=True)
with tempfile.TemporaryDirectory() as folder:
    measure = runpy.run_path(str(Path(__file__).with_name("cas-paid-swarm.py")))
    print(json.dumps(measure["run"](Path(folder), 120), indent=2))
