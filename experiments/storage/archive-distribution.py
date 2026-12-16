"""Run real cold outside readers and independent Archives on local IPC."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

with tempfile.TemporaryDirectory() as folder:
    output = Path(folder) / "samples"
    for long in [False, True]:
        for width in [0, 32, 64]:
            env = dict(os.environ, TN_DISTRIBUTION=str(output), TN_WIDTH=str(width))
            if long:
                env["TN_LONG"] = "yes"
            subprocess.run(["cargo", "test", "--release", "--locked", "--offline",
                            "--test", "spec", "--", "--input",
                            "features/services/archive_distribution.feature"],
                           env=env, check=True)
    rows = [json.loads(line) for line in output.read_text().splitlines()]
    for width in [None, 32, 64]:
        samples = [row for row in rows if row["width"] == width]
        assert {r["readers"] for r in samples if r["route"] == "shared"} == {1, 10, 100}
        assert any(r["blocks"] > 64 for r in samples)
        assert all(not r["origin_bytes"] for r in samples if r.get("warm"))
    print("distribution results")
    print(json.dumps(rows, separators=(",", ":")))
