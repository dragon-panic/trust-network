"""Reproduce the test-only inventory probe without installing or signing a release."""
import argparse
import hashlib
import json
from pathlib import Path
import tempfile

from build import component, copy_sources


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--update", action="store_true")
    args = parser.parse_args()
    source = Path(__file__).with_suffix(".rs")
    with tempfile.TemporaryDirectory() as work:
        root = copy_sources(Path(work))
        (root / "caller/src/lib.rs").write_bytes(source.read_bytes())
        wasm = component(root, "caller")
    declaration = dict(
        app="InventoryProbe", release="1.0.0", sequence=1,
        description="Ask for one inventory row and a private view in an isolated trial.",
        interface="tn:host@1.0.0", state="private-1", world="sandbox",
        features=["applications"], optional=[], offers=[],
        permissions=dict(profile="application-runtime/1", optional=[], required=[
            ["list-applications", "profile"], ["review-application", "selected"]]),
        network=[0] * 16, subject=[0] * 16, publisher=[0] * 32,
        length=len(wasm), sha256=list(hashlib.sha256(wasm).digest()))
    for suffix, data in [(".wasm", wasm), (".json", (json.dumps(declaration) + "\n").encode())]:
        dest = source.with_suffix(suffix)
        if args.update:
            dest.write_bytes(data)
        if dest.read_bytes() != data:
            raise SystemExit(f"mismatch in {dest}")
    print("Verified inventory probe", hashlib.sha256(wasm).hexdigest())


if __name__ == "__main__":
    main()
