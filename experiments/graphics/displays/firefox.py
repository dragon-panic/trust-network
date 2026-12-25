"""Run a local page with Firefox's headless screenshot driver and a private profile."""
from pathlib import Path
import os
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "tests/fixtures"))
from participants import require_offline


def capture(page, width, height):
    require_offline()
    with tempfile.TemporaryDirectory() as directory:
        work = Path(directory)
        html = work / "canvas.html"
        html.write_text(page)
        png = work / "canvas.png"
        env = dict(HOME=directory, PATH="/usr/bin", LANG="C.UTF-8", XDG_RUNTIME_DIR=directory)
        subprocess.run(["/usr/bin/firefox", "--headless", "--no-remote", "--profile", work,
                        "--window-size", f"{width},{height}", "--screenshot", png, html.as_uri()],
                       env=env, check=True, timeout=45)
        return subprocess.check_output(["ffmpeg", "-v", "error", "-i", png,
                                        "-f", "rawvideo", "-pix_fmt", "rgba", "-"])


if __name__ == "__main__":
    from check import compare, digest, page, recordings

    for path, frame in recordings([Path(arg) for arg in sys.argv[1:]]):
        files = [Path("/usr/lib/firefox/firefox"), HERE / "canvas.js", path]
        before = [digest(p.read_bytes()) for p in files]
        print(path.name, "Firefox, Canvas script and recording", *before, flush=True)
        width, height = frame["width"], frame["height"]
        result = capture(page(frame, probe=True), width, height + 1)
        if result[-4 * width:] != bytes([23, 100, 75, 255]) * width:
            raise ValueError("DOM focus, keyboard, list or resize probe failed")
        compare(path, frame, result[:-4 * width])
        if before != [digest(p.read_bytes()) for p in files]:
            raise ValueError("Artifact changed during replay")
