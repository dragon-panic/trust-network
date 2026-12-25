"""Compare a validated host replay with its software reference."""
import argparse
import base64
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent


def digest(data):
    return hashlib.sha256(data).hexdigest()


def page(frame, probe=False):
    script = (HERE / "canvas.js").read_bytes()
    integrity = base64.b64encode(hashlib.sha256(script).digest()).decode()
    data = json.dumps(frame, separators=(",", ":")).replace("<", r"\u003c")
    return f"""<!doctype html>
<meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'sha256-{integrity}'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'">
<title>Offline replay</title>
<style>
body {{margin:auto; max-width:{frame['width']}px; background:#faf9f3; color:#21362e; font:1rem system-ui}}
header, nav, output {{display:block; padding:.5rem}}
canvas {{display:block; width:100%; image-rendering:pixelated}}
button {{padding:.6rem; font:inherit}}
:focus-visible {{outline:.2rem solid #b14f16}}
.probe {{overflow:hidden}}
.probe header {{position:absolute; top:100%}}
.probe #marker {{height:1px}}
</style>
<body class="{'probe' if probe else 'preview'}">
<header><h1></h1><p id="description"></p>Recorded picture. Try a pointer or arrow key.
Escape returns to the list. Events stay on this page.</header>
<canvas tabindex="0" role="img" aria-describedby="description"></canvas>
<div id="marker"></div><nav aria-label="Selections"></nav><output></output>
<script id="frame" type="application/json">{data}</script>
<script>{script.decode()}</script>"""


def recordings(paths):
    if not paths:
        paths = sorted((HERE.parent / "fixtures").glob("*.json"))
    if not paths:
        raise ValueError("No replay recordings")
    for path in paths:
        yield path, json.loads(path.read_bytes())


def compare(path, frame, rgba):
    if len(rgba) != frame["width"] * frame["height"] * 4:
        raise ValueError("Unexpected pixel dimensions")
    reference = path.with_suffix(".rgba")
    expected = digest(reference.read_bytes()) if reference.exists() else path.with_suffix(".sha256").read_text().split()[0]
    actual = digest(rgba)
    if actual != expected:
        raise ValueError(f"{path} pixel mismatch {actual} expected {expected}")
    print(path.name, "RGBA", actual)


def build(work):
    executable = work / "sdl"
    flags = subprocess.check_output(["pkg-config", "--cflags", "--libs", "sdl3", "json-c"], text=True)
    subprocess.run(["cc", "-O2", "-Wall", "-Werror", HERE / "sdl.c", "-o", executable,
                    *flags.split()], check=True)
    return executable


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("frames", type=Path, nargs="*")
    parser.add_argument("--output", type=Path, help="keep executable and standalone preview pages")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as directory:
        work = args.output or Path(directory)
        work.mkdir(parents=True, exist_ok=True)
        program = build(work)
        for path, frame in recordings(args.frames):
            before = [digest(p.read_bytes()) for p in (program, path)]
            print(path.name, "SDL executable and recording", *before, flush=True)
            rgba = subprocess.check_output([program, path], env=dict(os.environ, SDL_VIDEO_DRIVER="dummy"))
            compare(path, frame, rgba)
            if before != [digest(p.read_bytes()) for p in (program, path)]:
                raise ValueError("Artifact changed during replay")
            if args.output:
                (work / path.with_suffix(".html").name).write_text(page(frame))
