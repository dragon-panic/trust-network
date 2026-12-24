"""Test selection runs inside the offline sandbox, after the kernel filter."""
import argparse
from concurrent.futures import ThreadPoolExecutor, as_completed
from contextlib import contextmanager
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time

from build_spec import PROGRAMS, SIGNATURE_PACKAGES
from probe import verify


# A stable, explicit selection for the edit loop. Keep time-dependent recovery,
# large transfers and complete media playback in the full acceptance suite.
QUICK = [
    Path("features", path + ".feature") for path in (
        # Keep the longest short features at the front of the queue.
        "network/cooperation", "network/networks", "network/collection_resolution",
        "services/record_directory", "services/resource_access", "applications/knowledge_gardens",
        "services/authorization", "services/screening", "network/event_history",
        "network/service_registration", "network/transit", "applications/personal_files",
        "services/production", "network/key_recognition", "services/tracker_time",
        "services/archive_boundaries", "services/resource_contracts", "applications/local_applications",
    )
]


# Start the slower process checks first so they overlap the shorter tests.
INTEGRATION = [
    Path("features", path + ".feature") for path in (
        "applications/private_collections", "applications/checked_edits", "services/block_market",
        "services/channels", "network/federation", "applications/personas", "services/recovery", "services/media_operators",
        "applications/tn", "network/devices", "services/archive_resources", "services/contributions",
        "applications/file_sharing", "applications/personal_network",
        "services/accounts", "services/archive", "applications/publications",
        "network/public_placement", "services/identity_resources", "services/voluntary_support",
    )
] + QUICK


def all_features():
    # Start long, clock-bound work early. Discovery always includes new files.
    first = ("archive_trackers", "merkle_trackers", "item_data", "cas_swarm",
             "media", "archive_groups", "indexed_media", "paid_media")
    priority = {name: i for i, name in enumerate(first)}
    return sorted(Path("features").rglob("*.feature"),
                  key=lambda p: (priority.get(p.stem, len(first)), p))


def run_feature(binary, feature):
    start = time.monotonic_ns()
    result = subprocess.run([binary, "--input", feature], capture_output=True,
                            env={**os.environ, "TN_TEST_WORKER": "1"})
    return result, (time.monotonic_ns() - start) // 1_000_000


def run_parallel(binary, features, jobs):
    # Replay each completed feature as a unit. Timing records from concurrent
    # harnesses must not interleave before each harness reports its count.
    failed = []
    with ThreadPoolExecutor(max_workers=jobs) as pool:
        pending = {pool.submit(run_feature, binary, f): f for f in features}
        for task in as_completed(pending):
            feature = pending.pop(task)
            result, elapsed = task.result()
            print("+", binary, "--input", feature, flush=True)
            sys.stdout.buffer.write(result.stdout)
            sys.stdout.flush()
            sys.stderr.buffer.write(result.stderr)
            sys.stderr.flush()
            if "TN_TEST_TIMINGS" in os.environ:
                emit("tests", elapsed, result.returncode == 0, feature=str(feature))
            if result.returncode:
                failed.append(str(feature))
    if failed:
        raise RuntimeError("failed features: " + ", ".join(failed))


def emit(phase, ms, passed, **details):
    print("tn-time", json.dumps(dict(phase=phase, ms=ms, passed=passed, **details)),
          file=sys.stderr, flush=True)


def run(*args):
    print("+", *args, flush=True)
    subprocess.run(args, check=True)


@contextmanager
def measure(phase, **details):
    if "TN_TEST_TIMINGS" not in os.environ:
        yield details
        return
    start = time.monotonic_ns()
    passed = False
    try:
        yield details
        passed = True
    finally:
        elapsed = (time.monotonic_ns() - start) // 1_000_000
        emit(phase, elapsed, passed, **details)


def main():
    from applications import GROUPS, CHECKS, selection
    parser = argparse.ArgumentParser(
        allow_abbrev=False, epilog="apps accepts groups (" + ", ".join(GROUPS) +
        ") and checks (" + ", ".join(CHECKS) + "). Default group is contracts.")
    parser.add_argument("--timings", action="store_true",
                        help="time build and tests on stderr, running scenarios one at a time")
    tiers = parser.add_mutually_exclusive_group()
    tiers.add_argument("--development", "--quick", dest="tier", action="store_const",
                       const="development", help="run short development checks")
    tiers.add_argument("--integration", dest="tier", action="store_const",
                       const="integration", help="include process and storage checks")
    tiers.add_argument("--system", dest="tier", action="store_const",
                       const="system", help="run all offline acceptance features")
    parser.add_argument("--jobs", type=int, choices=range(1, 5),
                        help="number of independent feature processes for spec")
    parser.add_argument("--standard", action="store_true",
                        help="use unmodified Cargo profiles for workspace")
    parser.add_argument("suite", nargs="?", default="ipc",
                        choices=["probe", "ipc", "architecture", "workspace", "spec", "experiment", "apps"])
    parser.add_argument("paths", nargs="*", type=Path)
    args = parser.parse_intermixed_args()
    if args.standard and args.suite != "workspace":
        parser.error("--standard requires workspace")
    if args.jobs and args.suite != "spec":
        parser.error("--jobs requires spec")
    args.jobs = args.jobs or (4 if args.tier else 1)
    if args.tier:
        if args.suite != "spec" or args.paths:
            parser.error("use a test tier with spec and no feature paths")
        if args.tier == "development":
            args.paths = QUICK
        elif args.tier == "integration":
            args.paths = INTEGRATION
    if (args.jobs > 1 or args.tier == "system") and not args.paths:
        args.paths = all_features()
        if not args.paths:
            parser.error("no features found")
    if args.suite == "apps":
        try:
            args.checks = selection([str(p) for p in args.paths])
        except ValueError as error:
            parser.error(str(error))
        args.paths = []
    if args.paths and args.suite not in ("spec", "ipc", "experiment"):
        parser.error("only spec, ipc and experiment take paths")
    if args.suite == "experiment" and not args.paths:
        parser.error("experiment needs script paths")
    for path in args.paths:
        parent, suffix = ("experiments", ".py") if args.suite == "experiment" else ("features", ".feature")
        if path.parts[:1] != (parent,) or ".." in path.parts or path.suffix != suffix or not path.is_file():
            parser.error(f"expected a {suffix} file under {parent}/")
    if args.timings:
        os.environ["TN_TEST_TIMINGS"] = "1"
    options = {}
    if args.suite == "apps":
        options["checks"] = args.checks
    if args.suite == "workspace":
        options["standard"] = args.standard
    if args.suite == "spec":
        options.update(jobs=args.jobs, features=len(args.paths), tier=args.tier)
    with measure("total", suite=args.suite, **options):
        execute(args)


def check_programs(directory, files=(*PROGRAMS, "outside-client", "note-reader", "spec"), label="Acceptance"):
    for name in [*files, "manifest.json"]:
        path = directory / name
        if not path.is_mount() or not os.statvfs(path).f_flag & os.ST_RDONLY:
            raise RuntimeError(f"expected a read-only mount for {name}, check installed launcher")
    manifest = (directory / "manifest.json").read_bytes()
    verify_programs(directory, files, json.loads(manifest))
    build_id = hashlib.sha256(manifest).hexdigest()[:16]
    print(label, "build", build_id, flush=True)
    return build_id


def verify_programs(directory, files, manifest):
    if set(manifest) != set(files):
        raise RuntimeError("unexpected program inventory")
    for name in files:
        with (directory / name).open("rb") as stream:
            if hashlib.file_digest(stream, "sha256").hexdigest() != manifest.get(name):
                raise RuntimeError(f"mixed or incomplete build at {name}, rebuild the selected suite")


def execute(args):
    for key in ["TMPDIR", "CARGO_HOME", "HOME"]:
        Path(os.environ[key]).mkdir(mode=0o700, exist_ok=True)
    with measure("probe"):
        verify(prebuilt=args.suite in ("spec", "apps"))
    if args.suite == "apps":
        import applications
        from build_apps import PROGRAMS as APP_PROGRAMS
        directory = Path("/work/target/bin")
        with measure("artifacts") as details:
            details["build_id"] = check_programs(directory, APP_PROGRAMS, "Application")
        applications.execute(directory, args.checks, measure)
        return
    if args.suite == "spec":
        directory = Path("/work/target/bin")
        with measure("artifacts") as details:
            details["build_id"] = check_programs(directory)
        os.environ["TN_TEST_BIN"] = str(directory)
        if args.jobs > 1:
            run_parallel(directory / "spec", args.paths, args.jobs)
            return
        for feature in args.paths or [None]:
            with measure("tests", feature=str(feature) if feature else "all"):
                run(directory / "spec", *(["--input", feature] if feature else []))
        return

    (Path(os.environ["CARGO_HOME"]) / "registry").symlink_to("/registry")
    if args.suite in ("architecture", "ipc"):
        with measure("architecture"):
            run("tests/architecture/verify.sh")
    if args.suite == "workspace":
        # rustdoc rereads source long after Cargo compiled the dependencies.
        # Keep the run independent of edits in the checkout during acceptance tests.
        with measure("snapshot"):
            snapshot = Path("target/checkout").absolute()
            snapshot.mkdir()
            for source in Path.cwd().iterdir():
                if source.name == "target":
                    continue
                if source.is_dir():
                    shutil.copytree(source, snapshot / source.name, symlinks=True,
                                    ignore=shutil.ignore_patterns("target", "__pycache__"))
                else:
                    shutil.copyfile(source, snapshot / source.name)
            os.chdir(snapshot)
        if not args.standard:
            # Cargo also applies this private profile to the applications and
            # the independent SDK client built from inside the test process.
            (Path(os.environ["CARGO_HOME"]) / "config.toml").write_text(
                "[profile.dev]\nincremental = false\n" +
                "".join(f"[profile.dev.package.{name}]\nopt-level = 2\n"
                        for name in SIGNATURE_PACKAGES)
            )
        test = ["cargo", "test", "--workspace", "--locked", "--offline"]
        if args.timings:
            with measure("build"):
                run(*test, "--no-run")
        with measure("tests"):
            run(*test)
    if args.suite == "ipc":
        test = ["cargo", "test", "--locked", "--offline", "--test", "spec"]
        if args.timings:
            with measure("build"):
                run(*test, "--no-run")
        for feature in args.paths or ["features/applications/tn.feature",
                                      "features/applications/personas.feature"]:
            with measure("tests", feature=str(feature)):
                run(*test, "--", "--input", feature)
    if args.suite == "experiment":
        with measure("build"):
            run("cargo", "build", "--workspace", "--locked", "--offline",
                "--features", "trust-tests/service-fixtures")
        for script in args.paths:
            with measure("experiment", script=str(script)):
                run("python3", script)


if __name__ == "__main__":
    try:
        main()
    except RuntimeError as error:
        sys.exit(f"tn-ipc-test: {error}")
