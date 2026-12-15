"""Run with tn-ipc-test experiment. A real signing agent imports Jo, then locks."""
from pathlib import Path
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time

sys.dont_write_bytecode = True
from prepare import BIN, HERE, ROOT, WALLET, command, prepare
from media.test import build, OUT
from media.host import Terminal, frame, until
from media.reads import watch_reads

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


def signed(stem, *options):
    return [PLAYER / "tn-app", "--signed", HERE / "fixtures" / f"{stem}.tnapp", *options]


def trace(stem, options):
    args = signed(stem, *options)
    with subprocess.Popen([*args, "--line"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          bufsize=0) as child:
        try:
            initial = until(child, b"Ready    Starts 0")
            assert (b"Watch film" if stem == "screening" else b"Play selected") in initial
            child.stdin.write(b"select 2\nplay\nno\n")
            until(child, b"Denied    Starts 0")
            child.stdin.write(b"play\nyes\n")
            until(child, b"Playing 00:00 / 00:04    Starts 1")
            child.stdin.write(b"pause\n")
            paused = until(child, b"Paused 00:00")
            if stem == "screening":
                assert b"Kerux / Intermission" in paused
            child.stdin.write(b"resume\n")
            until(child, b"Playing 00:00")
            child.stdin.write(b"seek 2\n")
            until(child, b"Playing 00:02 / 00:04    Starts 1")
            child.stdin.write(b"stop\n")
            until(child, b"Stopped    Starts 1")
            child.stdin.write(b"quit\n")
            assert child.wait(timeout=2) == 0
        finally:
            child.kill()
    print(stem, options[0], "denial, playback, pause, resume, seek, stop and exit passed", flush=True)


def check_source(library, expected, first_block):
    def call(*args):
        return subprocess.run([SOURCE, library, *args], capture_output=True, timeout=10)

    rows = json.loads(call("list").stdout)
    assert [row["label"] for row in rows] == ["Night screening", "The ferry"]
    revision = rows[0]["revision"]
    assert call("play", "2", revision, "0").returncode
    assert call("play", "1", revision, "11").returncode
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
        result = call("play", "1", revision, "10")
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
    assert call("play", "1", revision, "10").stdout == expected
    withheld = (folder / "blocks").rename(folder / "withheld")
    try:
        assert call("play", "1", revision, "10").stdout == expected
        viewer.write_text("reader")
        denied = call("play", "1", revision, "10")
        assert denied.returncode and not denied.stdout
    finally:
        viewer.write_text("jo")
        withheld.rename(folder / "blocks")
        del os.environ["TN_HOST_CACHE"]
    print(f"Cold seek reproduced {len(expected)} bytes without the first data block."
          " Invalid grants, share, edition, index and wrong viewer refused.", flush=True)


def continuous(library):
    args = signed("screening", "--source", library, "--line")
    with watch_reads(library / "1/share") as read, subprocess.Popen(
            args, stdin=subprocess.PIPE, stdout=subprocess.PIPE, bufsize=0) as child:
        try:
            until(child, b"Ready    Starts 0")
            child.stdin.write(b"play\nno\n")
            until(child, b"Denied    Starts 0")
            assert not read()
            start = time.monotonic()
            child.stdin.write(b"play\nyes\n")
            for second in range(40):
                until(child, f"Playing 00:{second:02} / 00:40    Starts 1".encode())
                assert read()
            until(child, b"Ended    Starts 1")
            elapsed = time.monotonic() - start
            assert 37 < elapsed < 46, elapsed
            child.stdin.write(b"quit\n")
            assert child.wait(timeout=2) == 0
            print(f"Cached 40-second screening took {elapsed:.3f} s", flush=True)
        finally:
            child.kill()


def screen(library):
    with Terminal(*signed("screening", "--source", library)) as t:
        t.frame(None, "Kerux / Library", "Night screening", "The ferry")
        t.frame(b"\r", "Host approval")
        frame(t, b"y", "Playing 00:00 / 00:40")
        frame(t, b" ", "Paused 00:00")
        frame(t, b" ", "Playing 00:00")
        for pos in range(2, 12, 2):
            frame(t, b"\x1b[C", f"Playing 00:{pos:02d}")
        assert "Starts 1" in frame(t, b"\x1b", "Stopped")
        t.exit(b"q")


def main():
    os.umask(0o077)
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        lab, library, home = work / "lab", work / "library", work / "agent"
        lab.mkdir()
        prepare(lab, library)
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
        expected = init + b"".join(p.read_bytes()[len(init):] for p in cuts[5:])
        draft = json.loads((lab / "staging1/draft.json").read_bytes())
        first_block = bytes(draft["data"][0]).hex()
        away = lab.rename(work / "offline")
        before, audit = digest(away), digest(home)
        check_source(library, expected, first_block)
        for stem in ("list", "screening"):
            trace(stem, ["--file", films[0], "40", "--file", films[1], "4"])
            trace(stem, ["--source", library])
        screen(library)
        continuous(library)
        assert before == digest(away) and audit == digest(home)
        away.rename(lab)
        balance = command(lab, "trust-share", "swarm", "balance", "village", "jo")
        assert json.loads(balance)["available"] == 9800
        print("Agent locked. Both apps and both sources passed. No new provider writes or charges.")


if __name__ == "__main__":
    subprocess.run(["cargo", "build", "--release", "--offline", "--locked", "-p", "kerux",
                    "--example", "tn-source", "--target-dir", OUT], check=True, cwd=ROOT)
    build(HERE / "media", "tn-decode", "headless")
    build(ROOT, "tn-app", "media")
    build(HERE, "tn-worker", "restricted")
    shutil.copy(PLAYER / "examples/tn-source", SOURCE)
    main()
