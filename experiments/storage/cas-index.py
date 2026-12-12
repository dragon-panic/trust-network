"""Measure release-build indexed file IO and verify SHA-256 while draining stdout."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import tempfile

import sys
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "network"))
import peak_memory

ROOT = Path(__file__).resolve().parents[2]
CLI = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")) / "release/trust-share"


def measured(args, directory, output):
    return peak_memory.measured([CLI, "cas", *args], directory, output)


def run(mib, directory):
    with tempfile.TemporaryDirectory(dir=directory) as tmp:
        root = Path(tmp)
        size = mib * 1024 * 1024
        with (root / "source").open("wb") as f:
            f.truncate(size)
        with (root / "source").open("rb") as f:
            expected = hashlib.file_digest(f, "sha256").hexdigest()
        packed, _, pack_rss = measured(["pack", "source", "blocks", "share"], root, json.load)
        digest, read_stats, read_rss = measured(
            ["read", "blocks", "share"], root, lambda stream: hashlib.file_digest(stream, "sha256").hexdigest()
        )
        if digest != expected:
            raise ValueError("decoded bytes differ from source")
        return dict(file_bytes=size, pack_peak_kib=pack_rss, read_peak_kib=read_rss,
                    sha256=digest, packed=packed, read=json.loads(read_stats))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--work", type=Path, default=None, help="directory for temporary ciphertext")
    args = parser.parse_args()
    print(json.dumps([run(mib, args.work) for mib in (32, 256)], indent=2))
