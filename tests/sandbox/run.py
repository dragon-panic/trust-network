"""Test selection runs inside the offline sandbox, after the kernel filter."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess

from probe import verify


def run(*args):
    print("+", *args, flush=True)
    subprocess.run(args, check=True)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("suite", nargs="?", default="ipc",
                        choices=["probe", "ipc", "architecture", "workspace", "spec", "experiment"])
    parser.add_argument("paths", nargs="*", type=Path)
    args = parser.parse_args()
    if bool(args.paths) != (args.suite in ("spec", "experiment")):
        parser.error("spec needs feature paths, experiment needs script paths")
    for path in args.paths:
        parent, suffix = ("features", ".feature") if args.suite == "spec" else ("experiments", ".py")
        if path.parts[:1] != (parent,) or ".." in path.parts or path.suffix != suffix or not path.is_file():
            parser.error(f"expected a {suffix} file under {parent}/")
    for key in ["TMPDIR", "CARGO_HOME", "HOME"]:
        Path(os.environ[key]).mkdir(mode=0o700, exist_ok=True)
    (Path(os.environ["CARGO_HOME"]) / "registry").symlink_to("/registry")
    verify()
    if args.suite in ("architecture", "ipc"):
        run("tests/architecture/verify.sh")
    if args.suite == "workspace":
        # rustdoc rereads source long after Cargo compiled the dependencies.
        # Keep the run independent of edits in the checkout during acceptance tests.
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
        run("cargo", "test", "--workspace", "--locked", "--offline")
    if args.suite in ("ipc", "spec"):
        for feature in args.paths or ["features/applications/tn.feature",
                                      "features/applications/personas.feature"]:
            run("cargo", "test", "--locked", "--offline", "--test", "spec", "--", "--input", feature)
    if args.suite == "experiment":
        run("cargo", "build", "--workspace", "--locked", "--offline")
        for script in args.paths:
            run("python3", script)


if __name__ == "__main__":
    main()
