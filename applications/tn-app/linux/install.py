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
FIXTURES = ROOT / "experiments/local-applications/fixtures"
PINS = ("TN_WORKER_SHA256", "TN_PRESENTER_SHA256", "TN_DECODER_SHA256", "TN_SOURCE_SHA256", "TN_SCREEN_SHA256")


def sha256(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def cargo(target, manifest, *args, pins=None, release=True):
    env = {k: v for k, v in os.environ.items() if k not in PINS}
    env.update(pins or {})
    subprocess.run(["cargo", "build", "--offline", "--locked", "--target-dir", target,
                    "--manifest-path", manifest / "Cargo.toml", *(["--release"] if release else []),
                    *args], cwd=ROOT, env=env, check=True)


def seed_inventory(out):
    with tempfile.NamedTemporaryFile(dir=out, delete=False) as staged:
        staged.write((LINUX / "reviewed.json").read_bytes())
    path = Path(staged.name)
    path.chmod(0o444)
    path.replace(out / "admissions.json")


def build(target, *, playback=None, source=False, debug=False):
    """Return the program directory and build inputs for nested Cargo checks."""
    target = target.resolve()
    out = target / ("debug" if debug else "release")
    cargo(target, LINUX / "worker", "--bin", "tn-worker")
    if debug:
        out.mkdir(parents=True, exist_ok=True)
        shutil.copy(target / "release/tn-worker", out / "tn-worker")
    seed_inventory(out)
    pins = {"TN_WORKER_SHA256": sha256(out / "tn-worker")}
    if source:
        cargo(target, ROOT, "-p", "kerux", "--example", "tn-source", "--example", "tn-screen",
              release=not debug)
        for name, pin in [("tn-source", "TN_SOURCE_SHA256"), ("tn-screen", "TN_SCREEN_SHA256")]:
            shutil.copy(out / "examples" / name, out / name)
            pins[pin] = sha256(out / name)
    if playback:
        media = LINUX / "media"
        cargo(target, media, "--bin", "tn-decode", release=not debug)
        pins["TN_DECODER_SHA256"] = sha256(out / "tn-decode")
        cargo(target, media, "--bin", "tn-present", "--features", playback,
              pins=pins, release=not debug)
        pins["TN_PRESENTER_SHA256"] = sha256(out / "tn-present")
    cargo(target, ROOT, "-p", "tn-app", "--features", "desktop",
          pins=pins, release=not debug)
    return out, pins


def copy_packages(inventory, packages):
    packages.mkdir(parents=True)
    reviewed = json.loads(inventory.read_bytes())
    pending = {item["sha256"] for item in reviewed}
    for package in sorted(FIXTURES.glob("*.tnapp")):
        data = package.read_bytes()
        digest = hashlib.sha256(data).hexdigest()
        if digest in pending:
            pending.remove(digest)
            (packages / package.name).write_bytes(data)
            (packages / package.name).chmod(0o444)
    if pending:
        raise ValueError(f"Missing reviewed packages: {sorted(pending)}")


def install(destination, target, playback, participant=False):
    out, _ = build(target, playback=playback, source=bool(playback))
    programs = ["tn-app", "tn-worker"]
    if participant:
        cargo(target, ROOT, "-p", "tn", "-p", "tn-agent", "-p", "tn-node")
        programs.extend(["tn", "tn-agent", "tn-node"])
    if playback:
        programs.extend(["tn-present", "tn-decode", "tn-source", "tn-screen"])
    destination.parent.mkdir(parents=True, exist_ok=True)
    if destination.exists():
        raise FileExistsError(destination)
    with tempfile.TemporaryDirectory(dir=destination.parent) as work:
        stage = Path(work) / "installation"
        stage.mkdir()
        packages = stage / "packages"
        seed_inventory(stage)
        for name in programs:
            shutil.copyfile(out / name, stage / name)
            (stage / name).chmod(0o555)
        copy_packages(stage / "admissions.json", packages)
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
    parser.add_argument("--build-only", action="store_true", help="leave programs in the target for experiments")
    args = parser.parse_args()
    if args.build_only == bool(args.directory):
        parser.error("choose a new installation directory or --build-only")
    if args.build_only and args.participant:
        parser.error("--participant requires an installation directory")
    if args.build_only:
        build(args.target_dir, playback=args.playback, source=bool(args.playback))
    else:
        install(args.directory, args.target_dir, args.playback, args.participant)


if __name__ == "__main__":
    main()
