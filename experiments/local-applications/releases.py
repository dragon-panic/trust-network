"""Run the three-installation trial including explicit restricted-worker starts."""
import os
import subprocess
from files import build, require_offline

if __name__ == "__main__":
    require_offline()
    build()
    for feature in ["resource_actions", "knowledge_gardens", "merkle_releases"]:
        subprocess.run(["cargo", "test", "--locked", "--offline", "--test", "spec", "--",
                        "--input", f"features/applications/{feature}.feature"],
                       env={**os.environ, "TN_PHOTO_TRIAL": "1"}, check=True)
