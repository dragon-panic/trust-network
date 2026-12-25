#!/usr/bin/env python3
"""Assemble one trusted Linux Application Host and its exact helpers offline."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

LINUX = Path(__file__).resolve().parent
ROOT = LINUX.parents[2]
FIXTURES = ROOT / "applications/fixtures"
PINS = ("TN_WORKER_SHA256", "TN_PRESENTER_SHA256", "TN_DECODER_SHA256", "TN_SOURCE_SHA256", "TN_SCREEN_SHA256")


def sha256(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def cargo(target, manifest, *args, pins=None):
    env = {k: v for k, v in os.environ.items() if k not in PINS}
    env.update(pins or {})
    subprocess.run(["cargo", "build", "--offline", "--locked", "--target-dir", target,
                    "--manifest-path", manifest / "Cargo.toml", "--release",
                    *args], cwd=ROOT, env=env, check=True)


def seed_inventory(out, *, empty=False):
    with tempfile.NamedTemporaryFile(dir=out, delete=False) as staged:
        staged.write(b"[]\n" if empty else (LINUX / "reviewed.json").read_bytes())
    path = Path(staged.name)
    path.chmod(0o444)
    path.replace(out / "admissions.json")


def build(target, *, playback=None, playground=False):
    """Build the host with its selected helpers and return the program directory."""
    target = target.resolve()
    out = target / "release"
    cargo(target, LINUX / "worker", "--bin", "tn-worker")
    pins = {"TN_WORKER_SHA256": sha256(out / "tn-worker")}
    if playback:
        media = LINUX / "media"
        cargo(target, media, "--bin", "tn-decode")
        pins["TN_DECODER_SHA256"] = sha256(out / "tn-decode")
        cargo(target, media, "--bin", "tn-present", "--features", playback, pins=pins)
        pins["TN_PRESENTER_SHA256"] = sha256(out / "tn-present")
    cargo(target, ROOT, "-p", "tn-app", "--features", "playground" if playground else "desktop", pins=pins)
    return out


def copy_packages(inventory, packages):
    packages.mkdir(parents=True)
    reviewed = json.loads(inventory.read_bytes())
    pending = {item["sha256"] for item in reviewed}
    if not pending:
        return
    for package in sorted(FIXTURES.glob("*.tnapp")):
        data = package.read_bytes()
        digest = hashlib.sha256(data).hexdigest()
        if digest in pending:
            pending.remove(digest)
            (packages / package.name).write_bytes(data)
            (packages / package.name).chmod(0o444)
    if pending:
        raise ValueError(f"Missing reviewed packages: {sorted(pending)}")


def provision(stage, *, empty=False):
    """Seed the local operator policy independently of compilation."""
    seed_inventory(stage, empty=empty)
    copy_packages(stage / "admissions.json", stage / "packages")


def install(destination, target, playback, participant=False, *, empty=False, playground=False):
    out = build(target, playback=playback, playground=playground)
    programs = ["tn-app", "tn-worker"]
    if participant:
        cargo(target, ROOT, "-p", "tn", "-p", "tn-agent", "-p", "tn-node")
        programs.extend(["tn", "tn-agent", "tn-node"])
    if playback:
        programs.extend(["tn-present", "tn-decode"])
    destination.parent.mkdir(parents=True, exist_ok=True)
    if destination.exists():
        raise FileExistsError(destination)
    with tempfile.TemporaryDirectory(dir=destination.parent) as work:
        stage = Path(work) / "installation"
        stage.mkdir()
        for name in programs:
            shutil.copyfile(out / name, stage / name)
            (stage / name).chmod(0o555)
        provision(stage, empty=empty)
        stage.rename(destination)
    print("Installed", destination, "with", playback or "no", "playback", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path, nargs="?", help="new installation directory")
    parser.add_argument("--target-dir", type=Path, default=ROOT / "target/tn-linux")
    outputs = parser.add_mutually_exclusive_group()
    outputs.add_argument("--playback", action="store_const", dest="playback", const="display")
    outputs.add_argument("--test-devices", action="store_const", dest="playback", const="headless")
    parser.add_argument("--participant", action="store_true", help="install the participant CLI, node and agent")
    parser.add_argument("--empty", action="store_true", help="start without reviewed applications or approvals")
    parser.add_argument("--build-only", action="store_true", help="build programs in the target without installing")
    args = parser.parse_args()
    if args.build_only == bool(args.directory):
        parser.error("choose a new installation directory or --build-only")
    if args.build_only and args.participant:
        parser.error("--participant requires an installation directory")
    if args.build_only:
        # Existing lab drivers run the built programs against a separate package directory.
        seed_inventory(build(args.target_dir, playback=args.playback), empty=args.empty)
    else:
        install(args.directory, args.target_dir, args.playback, args.participant, empty=args.empty)


if __name__ == "__main__":
    main()
