"""Check that a graphics envelope cannot stand in for an inspected WIT package."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile


def check(binary, packages):
    cases = Path("guest-kit/compat/cases.json").read_bytes()
    fixtures = Path("applications/fixtures")
    command = [str(binary), str(fixtures)]
    subprocess.run(command, input=cases, stdout=subprocess.DEVNULL, check=True)
    with tempfile.TemporaryDirectory() as directory:
        root = Path(directory)
        for package in fixtures.glob("*.tnapp"):
            if package.name != "notes.tnapp":
                (root / package.name).symlink_to(package.resolve())
        for package in packages:
            trial = package.read_bytes()
            (root / "notes.tnapp").write_bytes(trial)
            attempt = subprocess.run([str(binary), directory], input=cases, capture_output=True)
            # tn-compat is an assertion harness. inspect() returns "length"
            # for the trial domain bytes where the WIT manifest length goes.
            if attempt.returncode == 0 or b'Err` value: "length"' not in attempt.stderr:
                raise RuntimeError(f"expected package length refusal, got {attempt.stderr!r}")
            print(json.dumps({"release": hashlib.sha256(trial).hexdigest(),
                              "tn-compat": "length", "pinned_suite": "passed"}))


if __name__ == "__main__":
    if len(sys.argv) < 3:
        sys.exit("usage: ordinary.py TN-COMPAT PACKAGE [PACKAGE ...]")
    check(Path(sys.argv[1]), map(Path, sys.argv[2:]))
