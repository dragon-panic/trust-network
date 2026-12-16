"""Check the Directory slot boundary with live suppliers in distinct homes."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

with tempfile.TemporaryDirectory() as folder:
    output = Path(folder) / "result"
    subprocess.run(["cargo", "test", "--locked", "--offline", "--test", "spec",
                    "--", "--input", "features/services/archive_popularity.feature"],
                   env=dict(os.environ, TN_POPULARITY=str(output)), check=True)
    result = json.loads(output.read_bytes())
    assert (result["suppliers"], result["accepted"], result["rejected"]) == (65, 64, 1)
    print(json.dumps(result, indent=2))
