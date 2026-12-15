"""Compare the same SDK lookup at a standalone and a forwarding Directory."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

with tempfile.TemporaryDirectory() as folder:
    report = Path(folder) / "lookups.jsonl"
    subprocess.run(["cargo", "test", "--locked", "--offline", "--test", "spec", "--", "--input",
                    "features/services/record_directory.feature"],
                   env=dict(os.environ, TN_LOOKUP_REPORT=str(report)), check=True)
    direct, peered = [json.loads(row) for row in report.read_text().splitlines()]
    assert direct["internal_hops"] == direct["second_bytes"] == 0
    assert direct["first_bytes"] > 0 and peered["internal_hops"] == 1
    assert peered["first_bytes"] > 0 and peered["second_bytes"] > 0
    print(json.dumps(dict(standalone=direct, forwarded=peered, credits=0), indent=2))
