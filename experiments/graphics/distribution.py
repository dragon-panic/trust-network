"""Run both delivery routes in a disposable directory. No outside connections."""
import argparse
import json
from pathlib import Path
import shutil
import subprocess
import tempfile


def deliver(root, *options):
    g = Path("experiments/graphics")
    target = Path("target/graphics")
    for project, dest, flags in [(g/"delivery", "target/graphics-delivery", []),
                                 (g, target, ["--release", "--bin", "distribution"])]:
        subprocess.run(["cargo", "build", "--locked", "--offline", "--manifest-path",
                        project/"Cargo.toml", "--target-dir", dest, *flags], check=True)
    shutil.copyfile(g/"fixtures/river.pkg", root/"game.pkg")
    shutil.copyfile(g/"mill.rgba", root/"mill.rgba")
    shutil.copyfile(g/"river/valley.bin", root/"valley.bin")
    # The next chapter replaces grass with wheat fields. Same author format.
    valley = (root/"valley.bin").read_bytes()
    (root/"chapter.bin").write_bytes(valley[:12] + valley[12:].replace(b"\0", b"\2"))
    for name in ("photo.png", "film.webm", "cue.opus", "music.opus"):
        shutil.copyfile(g/"assets"/name, root/name)
    output = subprocess.check_output([target/"release/distribution", root, *options],
                                     timeout=None if "--choose" in options else 120)
    return json.loads(output)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--choose", action="store_true", help="ask each reader about the later packs")
    args = cli.parse_args()
    with tempfile.TemporaryDirectory() as work:
        options = ["--choose"] if args.choose else []
        print(json.dumps(deliver(Path(work), *options), indent=2))
