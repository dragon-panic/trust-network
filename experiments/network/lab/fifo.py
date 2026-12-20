"""The same indexed workload over the ordinary offline FIFO service."""
import json
from pathlib import Path
import subprocess
import tempfile

subprocess.run(["cargo", "build", "--offline", "--locked", "-p", "trust-tests",
                "--example", "workshop-screen"], check=True)
executable = Path("target/debug/examples/workshop-screen").resolve(strict=True)
with tempfile.TemporaryDirectory() as directory:
    run = subprocess.check_output([executable, "fifo"], cwd=directory, timeout=60)
    result = json.loads(run)
    assert result["segments"] == 4 and result["verified"] >= 3 * 262144
    assert 0 < result["connect_us"] <= result["opened_us"] < result["first_us"] < result["full_us"]
    print(json.dumps(result))
