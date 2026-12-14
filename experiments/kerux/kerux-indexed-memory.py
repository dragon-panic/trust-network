"""Compare publication and playback memory with identical segment sizes."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile

import sys
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "network"))
from peak_memory import measured

ROOT = Path(__file__).resolve().parents[2]
BIN = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")).resolve() / "release"


def run(root, count):
    work = root / str(count)
    work.mkdir()
    subprocess.run([BIN / "trust-share", "init", "village"], cwd=work, check=True,
                   stdout=subprocess.DEVNULL)
    segment = (root / "source/cut-01.webm").read_bytes()
    (work / "clip.webm").write_bytes(segment)
    (work / "film.m3u8").write_text(
        "#EXTM3U\n#EXT-X-INDEPENDENT-SEGMENTS\n" +
        "#EXTINF:2,\nclip.webm\n" * count + "#EXT-X-ENDLIST\n")
    expected = hashlib.sha256()
    init = (root / "source/init.webm").read_bytes()
    expected.update(init)
    for _ in range(count):
        expected.update(segment[len(init):])
    k = BIN / "kerux"
    _, _, publish_peak = measured(
        [k, "index", "village/wallets/mira.json", "film.m3u8", "Test", "staging", "edition"],
        work, lambda stream: stream.read())
    digest, stats, play_peak = measured(
        [k, "play-indexed", "edition", "staging/share.json", "staging/blocks",
         "session", "village/attachment.json", "village/wallets/reader.json"],
        work, lambda stream: hashlib.file_digest(stream, "sha256").hexdigest())
    if digest != expected.hexdigest():
        raise ValueError("playback differs from source")
    return dict(segments=count, segment_bytes=len(segment), media_bytes=count * len(segment),
                publish_peak_kib=publish_peak, play_peak_kib=play_peak,
                sha256=digest, playback=json.loads(stats))


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as temp:
        path = Path(temp)
        subprocess.run(["sh", ROOT / "experiments/kerux/kerux-indexed-film.sh", path / "source"], check=True)
        print(json.dumps([run(path, n) for n in (32, 256)], indent=2))
