"""Export a standalone source kit for an independent editor build."""
import argparse
import hashlib
from pathlib import Path
import shutil
import subprocess

HERE = Path(__file__).resolve().parent
KIT = HERE.parents[1] / "applications/guest-kit"


def export(dest):
    dest.mkdir()
    for project in ("crop", "square", "pack", "wit-host"):
        shutil.copytree(KIT / project, dest / project, ignore=shutil.ignore_patterns("target"))
    shutil.copyfile(KIT / "Cargo.lock", dest / "Cargo.lock")
    manifest = (KIT / "Cargo.toml").read_text()
    sections = manifest.split("[profile.release.package.")
    base = sections[0].split("[workspace.package]")[1]
    profiles = "".join("[profile.release.package." + section
                       for section in sections[1:] if section.startswith(("tn-crop]", "tn-square]")))
    (dest / "Cargo.toml").write_text(
        '[workspace]\nmembers = ["crop", "square", "pack"]\nresolver = "3"\n\n'
        f'[workspace.package]{base}{profiles}')
    subprocess.run(["cargo", "metadata", "--offline", "--filter-platform",
                    "wasm32-unknown-unknown", "--format-version", "1"],
                   cwd=dest, stdout=subprocess.DEVNULL, check=True)
    shutil.copyfile(HERE / "photo-kit.md", dest / "README.md")
    with (dest / "SHA256SUMS").open("w") as checks:
        for name in ("crop-previous.wasm", "crop.wasm", "square.wasm"):
            data = (HERE.parents[1] / "applications/guest-kit/fixtures" / name).read_bytes()
            print(hashlib.sha256(data).hexdigest(), " target/" + name, file=checks)
    script = dest / "build.sh"
    script.write_text('''#!/bin/sh
set -eu
cd "$(dirname "$0")"
case "$(rustc --version)" in
  'rustc 1.89.0 '*) ;;
  *) echo 'Use Rust 1.89.0 with the wasm32-unknown-unknown target' >&2; exit 1;;
esac
export CARGO_TARGET_DIR="$PWD/target"
export RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}/registry/src=/cargo"
build() {
    app="$1"
    module="$2"
    shift 2
    cargo build --release --locked --offline -p "tn-$module" --target wasm32-unknown-unknown "$@"
    cargo run --locked --offline -p tn-pack -- "target/wasm32-unknown-unknown/release/tn_$module.wasm" "target/$app.wasm"
}
build crop-previous crop
build crop crop --features clip
build square square
''')
    script.chmod(0o755)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    export(parser.parse_args().directory)
