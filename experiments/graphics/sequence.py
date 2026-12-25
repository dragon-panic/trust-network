"""Independent per-event comparisons through the two frozen displays."""
from hashlib import file_digest
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path("experiments/graphics")
sys.path.insert(0, str((ROOT / "displays").resolve()))
from check import build, page, digest
from firefox import capture, require_offline


def hashes(paths):
    result = {}
    for path in paths:
        with path.open("rb") as stream:
            result[path.name] = file_digest(stream, "sha256").hexdigest()
    return result


def run(name, trace, work, trial, sdl):
    package = ROOT / "fixtures" / f"{name}.pkg"
    programs = [package, trial, sdl, ROOT / "displays/canvas.js", Path("/usr/lib/firefox/firefox"),
                Path("/usr/lib/firefox/libxul.so")]
    before = hashes(programs)
    print("before", json.dumps(before, sort_keys=True), flush=True)
    events = json.loads(trace.read_bytes())
    expected = json.loads((ROOT / "results" / f"{name}-trace.json").read_bytes())
    assert len(events) == len(expected)
    inputs, frame = work / "inputs", work / name
    # Independently replay each prefix so the producer need not expose a frame stream.
    for index in range(len(events)):
        inputs.write_text(json.dumps(events[:index+1]))
        subprocess.run([trial, "run", package, inputs, frame], check=True, timeout=10)
        assert json.loads(frame.with_suffix(".log").read_bytes()) == expected[:index+1]
        recording = frame.with_suffix(".json")
        pixels = frame.with_suffix(".rgba").read_bytes()
        assert digest(pixels) == expected[index]["pixels"]
        native = subprocess.check_output([sdl, recording], env=dict(os.environ, SDL_VIDEO_DRIVER="dummy"),
                                         stderr=subprocess.PIPE, timeout=10)
        assert pixels == native, (name, index, "SDL")
        data = json.loads(recording.read_bytes())
        browser = capture(page(data, probe=True), data["width"], data["height"]+1)
        assert browser == pixels + bytes([23, 100, 75, 255])*data["width"], (name, index, "Canvas")
        print(name, index, digest(pixels), flush=True)
    after = hashes(programs)
    print("after", json.dumps(after, sort_keys=True), flush=True)
    assert before == after


if __name__ == "__main__":
    require_offline()
    subprocess.run(["cargo", "build", "--locked", "--offline", "--manifest-path", ROOT / "Cargo.toml",
                    "--bin", "trial", "--target-dir", "target/graphics", "--config", "profile.dev.debug=false"],
                   check=True)
    with tempfile.TemporaryDirectory() as folder:
        work = Path(folder)
        binary = Path("target/graphics/debug/trial")
        renderer = build(work)
        run("valley", ROOT / "trace.json", work, binary, renderer)
        run("chart", ROOT / "chart/trace.json", work, binary, renderer)
