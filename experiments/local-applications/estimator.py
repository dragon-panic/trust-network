"""Run signed catalog, offline guest and hosted parts trials on local IPC."""
import os
import subprocess
from files import build, require_offline

if __name__ == "__main__":
    require_offline()
    build()
    for feature in ["parts_orders", "merkle_estimator"]:
        subprocess.run(["cargo", "test", "--locked", "--offline", "--test", "spec", "--",
                        "--input", f"features/applications/{feature}.feature"],
                       env={**os.environ, "TN_ESTIMATE": "1"}, check=True)
