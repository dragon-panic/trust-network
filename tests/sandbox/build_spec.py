"""Build the offline acceptance programs from the checkout, without running them."""
import argparse
import fcntl
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time

SIGNATURE_PACKAGES = ("curve25519-dalek", "ed25519-dalek")
PROGRAMS = ("service-fixture", "trust-share", "tn", "tn-app", "tn-agent", "tn-node", "tn-recovery")


def profile():
    # Resolve the SDK client with its own lockfile. Cargo can reuse compatible
    # dependencies from the same target across the two workspaces.
    common = ["--offline", "--locked", "--profile", "ipc",
              "--config", 'profile.ipc.inherits="dev"',
              "--config", "profile.ipc.debug=false",
              "--config", "profile.ipc.incremental=false",
              "--config", "profile.ipc.strip=true"]
    # Every worker launch hashes its complete executable and signed package.
    # Optimize those operations in this test profile without weakening checks.
    for name in (*SIGNATURE_PACKAGES, "sha2", "digest", "block-buffer"):
        common.extend(["--config", f"profile.ipc.package.{name}.opt-level=2"])
    return common


def compile_programs(target):
    common = profile()
    bins = [flag for name in PROGRAMS for flag in ("--bin", name)]
    subprocess.run(["cargo", "build", *common, "--target-dir", target,
                    "--features", "tn-app/desktop,tn/test-worker,trust-tests/service-fixtures", *bins], check=True)
    subprocess.run(["cargo", "build", *common, "--target-dir", target,
                    "-p", "trust-tests", "--example", "note-reader"], check=True)
    output = subprocess.check_output([
        "cargo", "test", *common, "--target-dir", target, "-p", "trust-tests",
        "--test", "spec", "--no-run", "--message-format=json-render-diagnostics",
    ], text=True)
    # Cargo names the test executable with a hash. Never guess from a glob.
    spec, = [Path(row["executable"]) for row in map(json.loads, output.splitlines())
             if row["reason"] == "compiler-artifact" and row["target"]["name"] == "spec"
             and row["executable"]]
    subprocess.run(["cargo", "build", *common, "--target-dir", target,
                    "--manifest-path", "tests/architecture/consumer/Cargo.toml"], check=True)
    return {**{name: target / "ipc" / name for name in PROGRAMS}, "spec": spec,
            "note-reader": target / "ipc/examples/note-reader",
            "outside-client": target / "ipc/outside-client"}


def publish(programs, destination, label="Acceptance"):
    # Replace files instead of overwriting inodes already pinned by a reader.
    # Publish the manifest last. Readers reject any mixed generation.
    destination.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=destination.parent) as stage:
        files = {}
        for name, path in programs.items():
            copy = Path(stage, name)
            shutil.copyfile(path, copy)
            copy.chmod(0o400 if name == "admissions.json" else 0o500)
            with copy.open("rb") as stream:
                files[name] = hashlib.file_digest(stream, "sha256").hexdigest()
        manifest = json.dumps(files, sort_keys=True).encode()
        Path(stage, "manifest.json").write_bytes(manifest)
        for name in [*files, "manifest.json"]:
            os.replace(Path(stage, name), destination / name)
    print(label, "build", hashlib.sha256(manifest).hexdigest()[:16], "in", destination)


def build(output, *, cached=False, apps=False):
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=output.parent) as work:
        target = output.parent.parent / "tn-ipc-cache" if cached else Path(work)
        target.mkdir(exist_ok=True)
        # A second builder must not relink a helper between hashing it and
        # publishing the matching host. Runtime readers pin their own files.
        lock = os.open(output.parent, os.O_RDONLY | os.O_DIRECTORY)
        try:
            fcntl.flock(lock, fcntl.LOCK_EX)
            programs = compile_programs(target)
            publish(programs, output)
            if apps:
                from build_apps import compile_apps
                extra = compile_apps(target, Path(work), programs, profile())
                publish(extra, output.with_name("applications"), "Application")
        finally:
            os.close(lock)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--apps", action="store_true", help="also prepare the restricted application suite")
    parser.add_argument("--fresh", action="store_true", help="use disposable build output")
    args = parser.parse_args()
    os.chdir(Path(__file__).resolve().parents[2])
    start = time.monotonic()
    build(Path("target/debug/acceptance"), cached=not args.fresh, apps=args.apps)
    print(f"Prepared programs in {time.monotonic() - start:.3f} s")
