"""Run real outside readers under direct tracking and renewal-only failover.

The launcher mounts source read-only. Emit raw observations to stdout.
"""
import json
import os
from pathlib import Path
import subprocess
import tempfile


def trial(folder, service, width, double, long, repetition):
    output = folder / f"{service}-{width}-{double}-{long}-{repetition}"
    env = dict(os.environ, TN_DISTRIBUTION=str(output), TN_WIDTH=str(width))
    if service != "directory":
        env["TN_TRACKING"] = service
    if long:
        env["TN_LONG"] = "yes"
    if double is not None:
        env["TN_DOUBLE"] = str(double).lower()
    cmd = ["cargo", "test", "--release", "--locked", "--offline", "--test", "spec",
           "--", "--input", "features/services/archive_distribution.feature"]
    result = subprocess.run(cmd, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    if result.returncode:
        print(result.stdout.decode()[-4000:], flush=True)
        result.check_returncode()
    rows = [json.loads(line) for line in output.read_text().splitlines()]
    assert {r["readers"] for r in rows if r["route"] == "shared"} == ({1} if long else {1, 10, 100})
    assert all(not r.get("duplicate_purchases") for r in rows)
    for r in rows:
        r.update(service=service, double=double, repetition=repetition)
        print("observation", json.dumps(r, separators=(",", ":")), flush=True)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        for service in ("primary", "cascade", "directory"):
            for width, double in [(32, None), (64, False), (32, True), (64, True),
                                  (32, False), (64, None), (0, None)]:
                if service == "directory" and double is not None:
                    continue
                for repetition in range(2):
                    trial(Path(tmp), service, width, double, True, repetition)
                if (width, double) in [(32, None), (32, True), (64, False)]:
                    trial(Path(tmp), service, width, double, False, 0)
