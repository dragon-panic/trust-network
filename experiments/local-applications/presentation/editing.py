"""Measure explicit edit synchronization with the test host and signed guests.

Only private pipes and a disposable local profile. See presentation-editing.md.
"""
from contextlib import contextmanager
import hashlib
import json
import os
from pathlib import Path
import signal
import statistics
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tests/application-runtime"))
from publications import run, FIXTURES


def compose():
    """Feed two keysyms to the system Compose engine without touching a keyboard."""
    from ctypes import CDLL, c_char_p, c_int, c_void_p
    lib = CDLL("libxkbcommon.so.0")
    pointer = c_void_p
    for name in ("xkb_context_new", "xkb_compose_table_new_from_locale", "xkb_compose_state_new"):
        getattr(lib, name).restype = pointer
    context = pointer(lib.xkb_context_new(0))
    assert context
    table = pointer(lib.xkb_compose_table_new_from_locale(context, c_char_p(b"en_US.UTF-8"), 0))
    assert table
    state = pointer(lib.xkb_compose_state_new(table, 0))
    assert state
    try:
        for key, status in ((0xfe51, 1), (ord("e"), 2)):  # dead_acute, e
            assert lib.xkb_compose_state_feed(state, c_int(key)) == 1
            assert lib.xkb_compose_state_get_status(state) == status
        return chr(lib.xkb_compose_state_get_one_sym(state))
    finally:
        lib.xkb_compose_state_unref(state)
        lib.xkb_compose_table_unref(table)
        lib.xkb_context_unref(context)


def chunks(changes, group):
    for start in range(0, len(changes), group):
        yield "".join(changes[start:start+group])


def publisher(home, changes, group):
    # Match the signed composer's binding again on each accepted frame before
    # requesting the next event. Only the test driver supplies service replies.
    edits = list(chunks(changes, group))
    values = ["row\n" * 981]
    for chunk in edits:
        values.append(values[-1] + chunk)
    assert len(values[-1].encode()) == 4000
    events = [{"Activate": 25}, {"Reply": {"Completed": None}}]
    events += [{"Change": [116, value]} for value in values]
    events += [{"Activate": 20}, {"Reply": {"Refused": "Denied"}}]
    frames = run(home, "publisher", ["Intents", "Text", "Editions"], events)
    assert next(frames)["proposal"] is None
    assert next(frames)["proposal"] == {"Editions": {"SetupFeed": "home"}}
    binding = next(frames)["bindings"]
    assert binding == [{"PublicPost": {"action": 20, "draft": 116, "destination": "home"}}]
    for value in values:
        view = next(frames)
        assert view["proposal"] is None and view["bindings"] == binding
        assert field(view, "Multiline", 116) == value
    proposal = next(frames)["proposal"]
    assert proposal["Editions"]["Work"]["source"]["Text"] == values[-1]
    assert field(next(frames), "Multiline", 116) == values[-1]
    assert next(frames, None) is None
    return proposal


def field(frame, kind="TextField", ident=7):
    item, = [c[kind] for c in frame["controls"] if kind in c and c[kind]["id"] == ident]
    return item["value"]


@contextmanager
def notes(home, profile):
    started = time.perf_counter()
    with subprocess.Popen([home / "tn-app", "--profile", profile, "--packages", FIXTURES,
                           "--shortcut", "Notes", "--view-stream"], env={},
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE) as host:
        def children():
            return set(Path(f"/proc/{host.pid}/task/{host.pid}/children").read_text().split())

        def turn(ticket, action, delay=0, **fields):
            message = (json.dumps(dict(ticket=ticket, action=action, **fields),
                                  ensure_ascii=False) + "\n").encode()
            if delay:
                signal.pidfd_send_signal(editor, signal.SIGSTOP)
            try:
                host.stdin.write(message)
                host.stdin.flush()
                if delay:
                    time.sleep(delay)
            finally:
                if delay:
                    signal.pidfd_send_signal(editor, signal.SIGCONT)
            reply = host.stdout.readline()
            return json.loads(reply), len(message) + len(reply)

        try:
            welcome = json.loads(host.stdout.readline())
            before = children()
            view, _ = turn(welcome["ticket"], "activate", id=1)
            assert view["title"] == "Notes"
            pid, = children() - before
            editor = os.pidfd_open(int(pid))
            try:
                startup = time.perf_counter() - started
                rss = sum(int(Path(f"/proc/{p}/status").read_text().split("VmRSS:")[1].split()[0])
                          for p in [host.pid, *children()])
                yield view, turn, editor, startup, rss
            finally:
                os.close(editor)
        finally:
            host.kill()
            host.wait()


def measure(home, changes, group, delay):
    with tempfile.TemporaryDirectory() as profile, notes(home, profile) as session:
        view, turn, _, startup, rss = session
        value = "r" * 3924
        view, _ = turn(view["ticket"], "change", id=7, value=value)
        assert field(view) == value
        total_bytes, calls = 0, []
        start = time.perf_counter()
        for chunk in chunks(changes, group):
            value += chunk
            then = time.perf_counter()
            stale = view["ticket"]
            fresh, size = turn(stale, "change", delay, id=7, value=value)
            assert fresh["instance"] == view["instance"] and fresh["ticket"] != stale
            assert field(fresh) == value and not fresh["notice"]
            assert any(c.get("Button", [None])[0] == 9 for c in fresh["controls"])
            view = fresh
            total_bytes += size
            calls.append(time.perf_counter() - then)
        elapsed = time.perf_counter() - start
        assert len(value.encode()) == 4000
        ignored, _ = turn(stale, "activate", id=9)
        assert ignored["controls"] == view["controls"] and not ignored["notice"]
        refused, _ = turn(ignored["ticket"], "activate", id=9)
        assert refused["notice"] == "Unavailable" and field(refused) == value
        return (elapsed * 1000, statistics.median(calls) * 1000, total_bytes, startup * 1000, rss)


def loss(home):
    with tempfile.TemporaryDirectory() as profile:
        with notes(home, profile) as (view, turn, editor, *_):
            saved, _ = turn(view["ticket"], "change", id=7, value="accepted")
            rejected, _ = turn(saved["ticket"], "change", id=7, value="x"*4001)
            assert field(rejected) == "accepted"
            signal.pidfd_send_signal(editor, signal.SIGKILL)
            lost, _ = turn(rejected["ticket"], "change", id=7, value="accepted + local")
            assert "Worker lost" in lost["notice"]
        with notes(home, profile) as (view, *_):
            assert field(view) == "accepted"


def main(home):
    signal.alarm(90)
    for path in [home / "tn-app", home / "tn-worker", home / "admissions.json",
                 *(FIXTURES / f"{name}.tnapp" for name in ("notes", "sidebar", "publisher"))]:
        print(path.name, path.stat().st_size, hashlib.sha256(path.read_bytes()).hexdigest())
    accent = compose()
    assert accent == "é"
    # The 65th edit leaves a partial batch. Flush it before attempting Save.
    changes = list(("Orchard" + accent) * 8) + ["🌹"]
    assert publisher(home, changes, 1) == publisher(home, changes, 8)
    loss(home)
    print("Composition, multiline draft, proposal, rejection and restart passed.")
    print("delay_ms group total_ms median_turn_ms bytes startup_ms summed_rss_KiB")
    for delay in (0, .012):
        samples = {1: [], 8: []}
        for _ in range(5):
            for group in samples:
                samples[group].append(measure(home, changes, group, delay))
        for group, rows in samples.items():
            print(int(delay * 1000), group,
                  *(round(statistics.median(column), 3) for column in zip(*rows)))


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve())
