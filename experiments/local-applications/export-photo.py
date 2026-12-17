"""Export a standalone source kit for an independent editor build."""
import argparse
from pathlib import Path
import shutil
import subprocess

HERE = Path(__file__).resolve().parent


def export(dest):
    dest.mkdir()
    for name in ["crop/Cargo.toml", "crop/src/lib.rs", "wit-photo/photo.wit",
                 "pack/Cargo.toml", "pack/src/main.rs", "Cargo.lock", "fixtures/crop-1.3.sha256"]:
        (dest / name).parent.mkdir(exist_ok=True, parents=True)
        shutil.copyfile(HERE / name, dest / name)
    manifest = (HERE / "Cargo.toml").read_text()
    settings = manifest.split("[workspace.package]")[1].split("[profile.")[0]
    profile = manifest.split("[profile.release.package.tn-crop]")[1].split("[profile.")[0]
    (dest / "Cargo.toml").write_text(
        '[workspace]\nmembers = ["crop", "pack"]\nresolver = "3"\n\n'
        f'[workspace.package]{settings}[profile.release.package.tn-crop]{profile}')
    # Let Cargo prune packages outside this workspace while retaining the
    # locked dependencies for the guest and packer.
    subprocess.run(["cargo", "metadata", "--offline", "--filter-platform",
                    "wasm32-unknown-unknown", "--format-version", "1"],
                   cwd=dest, stdout=subprocess.DEVNULL, check=True)
    shutil.copyfile(HERE / "photo-kit.md", dest / "README.md")
    script = dest / "build.sh"
    script.write_text('''#!/bin/sh
set -eu
cd "$(dirname "$0")"
case "$(rustc --version)" in
  'rustc 1.89.0 '*) ;;
  *) echo 'Use Rust 1.89.0 with the wasm32-unknown-unknown target' >&2; exit 1;;
esac
export CARGO_TARGET_DIR="$PWD/target"
export RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}/registry/src=/cargo --remap-path-prefix=$PWD=/src"
cargo build --release --locked --offline -p tn-crop --target wasm32-unknown-unknown
cargo run --locked --offline -p tn-pack -- target/wasm32-unknown-unknown/release/tn_crop.wasm editor.wasm
sha256sum editor.wasm
''')
    script.chmod(0o755)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    export(parser.parse_args().directory)
