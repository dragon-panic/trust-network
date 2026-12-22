"""Exercise the encrypted cache with the signing agent locked and the lab offline."""
import argparse
from pathlib import Path
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
from prepare import BIN, HERE, ROOT, WALLET, command, prepare
from media.test import build_trial, OUT
from media.reads import watch_reads
from media import desktop

sys.path.insert(0, str(ROOT / "experiments/identity"))
from tn import agent

PLAYER = OUT / "release"
SOURCE = PLAYER / "tn-source"


def lock(root, home):
    tn = BIN / "tn"
    args = [tn, "--home", home]
    with agent(tn, home, b"yes\n"):
        subprocess.check_output([*args, "identity", "import", "jo", root / WALLET])
        assert json.loads(subprocess.check_output([*args, "agent", "status"]))["keys"] == 1
        subprocess.check_output([*args, "agent", "lock"])
    assert subprocess.run([*args, "agent", "status"], capture_output=True).returncode
    os.environ["TN_HOME"] = str(home)


def digest(root):
    return {path.relative_to(root): hashlib.sha256(path.read_bytes()).digest()
            for path in root.rglob("*") if path.is_file()}


def check_source(library, expected, first_block, seek):
    def call(*args):
        return subprocess.run([SOURCE, library, *args], capture_output=True, timeout=10)

    rows = json.loads(call("list").stdout)
    assert [row["label"] for row in rows] == ["Night screening", "The ferry"]
    assert rows[0]["segment"] == 2 and seek + 1 < rows[0]["seconds"]
    revision = rows[0]["revision"]
    assert call("play", "2", revision, "0").returncode
    assert call("play", "1", revision, str(seek + 1)).returncode
    folder = library / "1"
    child = json.loads((folder / "share").read_bytes())
    index = bytes(child["share"]["root"]).hex()
    # Remove the publisher's first data block. A cold indexed seek must
    # authenticate the index and suffix without reading the opening range.
    original = folder / "blocks" / first_block
    saved = original.rename(folder / "withheld")
    try:
        failed = call("play", "1", revision, "0")
        assert failed.returncode and not failed.stdout
        result = call("play", "1", revision, str(seek))
        assert result.returncode == 0 and result.stdout == expected
    finally:
        saved.rename(original)
    for name in ("edition", "pass", "share", f"blocks/{index}"):
        path = folder / name
        saved = path.read_bytes()
        try:
            path.write_bytes(b"invalid")
            failed = call("play", "1", revision, "0")
            assert failed.returncode and not failed.stdout
        finally:
            path.write_bytes(saved)
    viewer = library / "viewer"
    try:
        viewer.write_text("reader")
        assert call("list").returncode
    finally:
        viewer.write_text("jo")
    cache = library.parent / "app-host"
    os.environ["TN_HOST_CACHE"] = str(cache)
    assert call("play", "1", revision, str(seek)).stdout == expected
    withheld = (folder / "blocks").rename(folder / "withheld")
    try:
        assert call("play", "1", revision, str(seek)).stdout == expected
        viewer.write_text("reader")
        denied = call("play", "1", revision, str(seek))
        assert denied.returncode and not denied.stdout
    finally:
        viewer.write_text("jo")
        withheld.rename(folder / "blocks")
        del os.environ["TN_HOST_CACHE"]
    print(f"Cold seek reproduced {len(expected)} bytes without the first data block."
          " Invalid grants, share, edition, index and wrong viewer refused.", flush=True)


def main(full):
    # Two two-second cuts suffice to withhold the first block, reject an
    # unaligned seek and decode the next cut. Keep the duration limit opt-in.
    count, seek = (20, 10) if full else (2, 2)
    seconds = 2 * count
    os.umask(0o077)
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        lab, library, home = work / "lab", work / "library", work / "agent"
        lab.mkdir()
        prepare(lab, library, indexed_cuts=count)
        lock(lab, home)
        # Retain only the fixture films for reference. The source cannot
        # reach a running service. The original lab paths cease to exist.
        films = []
        for i in (1, 2):
            film = work / f"film{i}"
            (lab / f"source{i}").rename(film)
            films.append(film / "film.webm")
        init = (work / "film1/init.webm").read_bytes()
        cuts = sorted((work / "film1").glob("cut-*.webm"))
        assert len(cuts) == count
        expected = init + b"".join(p.read_bytes()[len(init):] for p in cuts[seek // 2:])
        draft = json.loads((lab / "staging1/draft.json").read_bytes())
        first_block = bytes(draft["data"][0]).hex()
        away = lab.rename(work / "offline")
        before, audit = digest(away), digest(home)
        check_source(library, expected, first_block, seek)
        for guest in ("Player", "Screenings"):
            with watch_reads(films[0]) as first:
                desktop.trace(PLAYER, HERE.parents[1] / "applications/guest-kit/fixtures", guest,
                              ["--film", films[0], str(seconds), "--film", films[1], "4"],
                              films[1], "Local film 2", finish_replay=full)
                assert not first()
        desktop.cached(PLAYER, HERE.parents[1] / "applications/guest-kit/fixtures", library, seconds, seek, full=full)
        assert before == digest(away) and audit == digest(home)
        away.rename(lab)
        balance = command(lab, "trust-share", "swarm", "balance", "village", "jo")
        assert json.loads(balance)["available"] == 9800
        print("Agent locked. Both apps and both sources passed. No new provider writes or charges.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--full", action="store_true", help="time the full 40 seconds and every replay")
    args = parser.parse_args()
    if "TN_APP_BIN" not in os.environ:
        build_trial()
    main(args.full)
