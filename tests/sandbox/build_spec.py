"""Build the offline acceptance programs from the checkout, without running them."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

SIGNATURE_PACKAGES = ("curve25519-dalek", "ed25519-dalek")
PROGRAMS = ("kerux", "trust-share", "tn", "tn-app", "tn-agent", "tn-node", "tn-recovery")


def compile_programs(target):
    # Resolve the SDK client with its own lockfile. Cargo can reuse compatible
    # dependencies from the same temporary target across the two workspaces.
    common = ["--offline", "--locked", "--profile", "ipc",
              "--config", 'profile.ipc.inherits="dev"',
              "--config", "profile.ipc.debug=false",
              "--config", "profile.ipc.incremental=false",
              "--config", "profile.ipc.strip=true"]
    for name in SIGNATURE_PACKAGES:
        common.extend(["--config", f"profile.ipc.package.{name}.opt-level=2"])
    bins = [flag for name in PROGRAMS for flag in ("--bin", name)]
    subprocess.run(["cargo", "build", *common, "--target-dir", target,
                    "--features", "tn-app/files,tn-app/desktop", *bins], check=True)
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


def publish(programs, destination):
    # Replace files instead of overwriting inodes already pinned by a reader.
    # Publish the manifest last. Readers reject any mixed generation.
    destination.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=destination.parent) as stage:
        files = {}
        for name, path in programs.items():
            copy = Path(stage, name)
            shutil.copyfile(path, copy)
            copy.chmod(0o500)
            with copy.open("rb") as stream:
                files[name] = hashlib.file_digest(stream, "sha256").hexdigest()
        manifest = json.dumps(files, sort_keys=True).encode()
        Path(stage, "manifest.json").write_bytes(manifest)
        for name in [*files, "manifest.json"]:
            os.replace(Path(stage, name), destination / name)
    print("Acceptance build", hashlib.sha256(manifest).hexdigest()[:16], "in", destination)


def build(output):
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=output.parent) as work:
        publish(compile_programs(Path(work)), output)


if __name__ == "__main__":
    os.chdir(Path(__file__).resolve().parents[2])
    build(Path("target/debug/acceptance"))
