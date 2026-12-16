"""Compare partial coverage through one record Directory after an eviction."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

with tempfile.TemporaryDirectory() as folder:
    subprocess.run(["cargo", "test", "--locked", "--offline", "--test", "spec",
                    "--", "--input", "features/services/archive_groups.feature"],
                   env=dict(os.environ, TN_GROUP_REPORT=folder), check=True)
    rows = [json.loads((Path(folder) / f"{width or 0}.json").read_bytes())
            for width in [None, 32, 64]]
    assert [r["width"] for r in rows] == [None, 32, 64]
    assert all(r["gap_directory_bytes"] > 0 and r["resume_directory_bytes"] > 0
               and r["requested_bytes"] == 18768 for r in rows)
    print(json.dumps(rows, indent=2))
