"""Replay the pinned valley and Notes fixtures on private, restricted workers."""
from contextlib import contextmanager
from hashlib import sha256
import json
import os
from pathlib import Path
import resource
import select
import shutil
import signal
import statistics
import struct
import subprocess
import tempfile
from time import monotonic_ns as now, process_time_ns, sleep

G = Path(__file__).resolve().parents[1]
ROOT = G.parents[1]
TARGET = ROOT / "target/graphics"
WORKER = ROOT / "target/debug/applications/tn-worker"
OBSERVER = TARGET / "observer/release/tn-worker"
TRACE = json.loads((G / "trace.json").read_text())
REFERENCE = json.loads((G / "results/valley-trace.json").read_text())
NOTES = json.loads((ROOT / "tests/application-runtime/presentation-traces.json").read_text())["notes"]
DIGESTS = {"Notes": NOTES["sha256"],
           "Valley": "3f381fa0427e6bed4b6062c41a74261dda10dea0a8da4e18bbc5e98b655f4268"}
CALL = 0.250


def timeout(*_):
    raise TimeoutError("pipe deadline")


@contextmanager
def deadline(seconds):
    end = now() + seconds * 10**9
    signal.setitimer(signal.ITIMER_REAL, seconds)
    try:
        yield
        if now() > end:
            timeout()
    finally:
        signal.setitimer(signal.ITIMER_REAL, 0)


def read(proc, count):
    data = proc.stdout.read(count)
    if len(data) != count:
        raise EOFError("short response")
    return data


def send(proc, data):
    proc.stdin.write(struct.pack("<I", len(data)))
    proc.stdin.write(data)
    proc.stdin.flush()


def response(proc):
    size, = struct.unpack("<I", read(proc, 4))
    assert 0 < size <= 256 * 1024
    return read(proc, size)


def status(pid):
    return dict(line.split(":", 1) for line in Path(f"/proc/{pid}/status").read_text().splitlines())


def scheduled(proc):
    return int(Path(f"/proc/{proc.pid}/schedstat").read_text().split()[0])


@contextmanager
def pipes(*args):
    with subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          cwd="/", env={}, stderr=subprocess.DEVNULL) as proc:
        try:
            yield proc
        finally:
            proc.kill()
            proc.wait()


@contextmanager
def worker(directory, name, report, timed=False, *, fixture=None, binary=None):
    if fixture is None:
        fixture = (TARGET / "workload.tnapp" if name == "Valley" else
                   ROOT / "applications/fixtures/notes.tnapp")
    package = fixture.read_bytes()
    assert sha256(package).hexdigest() == DIGESTS[name]
    start = now()
    with pipes(directory / (binary or ("observer" if timed else "stock")), "--load") as proc:
        remaining = 2 - (now() - start) / 1e9
        assert remaining > 0
        with deadline(remaining):
            assert read(proc, 4) == b"TNR2"
            send(proc, package)
            if timed:
                report["compile_and_check_ns"], = struct.unpack("<Q", read(proc, 8))
            assert read(proc, 4) == b"TNA1"
            report["startup_ns"] = now() - start
            assert report["startup_ns"] <= 2_000_000_000
        info = status(proc.pid)
        assert int(info["Seccomp_filters"]) == int(status("self")["Seccomp_filters"]) + 1
        assert int(info["NoNewPrivs"]) == 1 and int(info["CapEff"], 16) == 0
        assert os.getsid(proc.pid) == proc.pid
        yield proc
        if proc.poll() is None:
            report.update(resources(proc))


def resources(proc):
    info = status(proc.pid)
    return dict(cpu_ns=scheduled(proc), peak_rss_kib=int(info["VmHWM"].split()[0]),
                peak_mapped_kib=int(info["VmPeak"].split()[0]))


def call(proc, state, event, samples, timed=False, *, split_pipe=False):
    with deadline(CALL):
        start = now()
        assert not select.select([proc.stdout], [], [], 0)[0]
        request = json.dumps([state, event], separators=(",", ":")).encode()
        assert len(request) <= 256 * 1024
        encoded = now()
        send(proc, request)
        if split_pipe:
            sent = now()
        if timed:
            inner = struct.unpack("<5Q", read(proc, 40))
        reply = response(proc)
        received = now()
        frame = json.loads(reply)["Ok"]
        assert len(frame["state"]) <= 16384
        assert not select.select([proc.stdout], [], [], 0)[0]
        end = now()
    row = dict(request_bytes=len(request), reply_bytes=len(reply), encode_ns=encoded - start,
               round_trip_ns=received - encoded, decode_ns=end - received, total_ns=end - start)
    if split_pipe:
        row.update(write_ns=sent - encoded, wait_and_read_ns=received - sent)
    if timed:
        row.update(zip(("parse_ns", "instantiate_ns", "call_and_lift_ns", "serialize_ns",
                        "fuel_used"), inner))
        row["pipe_and_other_ns"] = received - encoded - sum(inner[:4])
    samples.append(row)
    return frame


def summary(rows):
    return dict(turns=len(rows), longest_ns=max(r["total_ns"] for r in rows),
                median={k: statistics.median(r[k] for r in rows) for k in rows[0]},
                totals={k: sum(r[k] for r in rows) for k in rows[0]})


def draw(display, batch, row):
    with deadline(CALL):
        start = now()
        send(display, batch)
        assert read(display, 1) == b"B"
        ack = now()
        display.stdin.write(b"+")
        display.stdin.flush()
        validate, paint = struct.unpack("<QQ", read(display, 16))
        ready = now()
        display.stdin.write(b"+")
        display.stdin.flush()
        pixels = read(display, 800 * 450 * 4)
        end = now()
    row.update(batch_bytes=len(batch), rgba_bytes=len(pixels), batch_ack_ns=ack - start,
               validate_ns=validate, paint_ns=paint, rgba_read_ns=end - ready,
               display_ns=end - start)
    return sha256(pixels).hexdigest()


@contextmanager
def renderer():
    with pipes(TARGET / "release/pipe") as display:
        with deadline(2):
            assert read(display, 4) == b"PIPE"
        yield display


def replay(directory, timed):
    valley, editor = {}, {}
    game_rows, edit_rows = [], []
    with renderer() as display:
        with worker(directory, "Valley", valley, timed) as game, \
                worker(directory, "Notes", editor, timed) as notes:
            start = now()
            host = process_time_ns()
            state, draft = [], []
            open_event = {"Open": dict(available=NOTES["features"], shortcuts=[], request=None)}
            turns = [(open_event, None), *NOTES["turns"]]
            for i, ((kind, a, b), reference) in enumerate(zip(TRACE, REFERENCE, strict=True)):
                assert [kind, a, b] == reference["event"]
                frame = call(game, state, {"Change": [kind, f"{a},{b}"]}, game_rows, timed)
                assert frame["proposal"] is None and not frame["controls"]
                state, batch = frame["state"][:28], bytes(frame["state"][28:])
                assert state == reference["state"] and sha256(batch).hexdigest() == reference["batch"]
                assert draw(display, batch, game_rows[-1]) == reference["pixels"]
                if i < len(turns):
                    event, proposal = turns[i]
                    result = call(notes, draft, event, edit_rows, timed)
                    assert result["proposal"] == proposal
                    draft = result["state"]
                    if proposal and "SaveText" in proposal:
                        before = [scheduled(p) for p in (game, notes)]
                        sleep(0.1)
                        for p, record, cpu in zip((game, notes), (valley, editor), before):
                            record["review_idle_cpu_ns"] = scheduled(p) - cpu
            assert NOTES["retained"]["7"].encode() in bytes(draft)
            elapsed = now() - start
            cpu = process_time_ns() - host
        display_usage = resources(display)
    valley.update(summary(game_rows))
    editor.update(summary(edit_rows))
    return dict(valley=valley, notes=editor, display=display_usage, replay_wall_ns=elapsed,
                driver_cpu_ns=cpu)


def child_cpu():
    usage = resource.getrusage(resource.RUSAGE_CHILDREN)
    return round(1e9 * (usage.ru_utime + usage.ru_stime))


def sustain(directory):
    # Replay the same final selection from a fixed checkpoint until the
    # cumulative process limit. Compare exact JSON without parsing each reply.
    state = REFERENCE[-2]["state"]
    kind, a, b = TRACE[-1]
    event = {"Change": [kind, f"{a},{b}"]}
    request = json.dumps([state, event], separators=(",", ":")).encode()
    report = {}
    start = now()
    cpu = child_cpu()
    with worker(directory, "Valley", report) as proc:
        turns = 0
        while True:
            if turns % 256 == 0:
                report["before_loss"] = resources(proc)
                assert now() - start < 120_000_000_000
            try:
                with deadline(CALL):
                    send(proc, request)
                    reply = response(proc)
                    if not turns:
                        expected = reply
                    assert reply == expected
            except (EOFError, BrokenPipeError):
                assert proc.wait(timeout=CALL) == -signal.SIGKILL
                assert report["before_loss"]["cpu_ns"] > 9_000_000_000
                break
            turns += 1
        report.update(turns=turns, wall_ns=now() - start, cpu_at_loss_ns=child_cpu() - cpu)
    with worker(directory, "Valley", report.setdefault("restart", {})) as proc:
        frame = call(proc, state, event, [])
        assert frame == json.loads(expected)["Ok"]
        assert frame["state"][:28] == REFERENCE[-1]["state"]
        assert sha256(bytes(frame["state"][28:])).hexdigest() == REFERENCE[-1]["batch"]
        # CPU accounting can stop slightly before the nominal second. Keep
        # going after restart to cross the original ten seconds in aggregate.
        resumed = 0
        while report["cpu_at_loss_ns"] + scheduled(proc) < 10_100_000_000:
            with deadline(CALL):
                send(proc, request)
                assert response(proc) == expected
            resumed += 1
        report["resumed_repeats"] = resumed
    report["cumulative_cpu_ns"] = child_cpu() - cpu
    assert report["cumulative_cpu_ns"] > 10_000_000_000
    return report


def faults(directory):
    report = {}
    with worker(directory, "Valley", {}) as proc:
        state = [1] * 16384
        assert call(proc, state, {"Activate": 3}, [])["state"] == state
        for figures in range(100, 151):
            state = []
            for i, (kind, a, b) in enumerate(TRACE):
                if i == 0:
                    a = figures
                with deadline(CALL):
                    send(proc, json.dumps([state, {"Change": [kind, f"{a},{b}"]}]).encode())
                    result = json.loads(response(proc))
                if result == {"Err": "state limit"}:
                    report.setdefault("first_incomplete_trace", dict(figures=figures, event=i))
                    break
                payload = result["Ok"]["state"]
                assert len(payload) <= 16384
                state = payload[:28]
                if i == 0:
                    report["last_initial_payload_bytes"] = len(payload)
            else:
                continue
            if i == 0:
                report["first_initial_frame_over_16k_figures"] = figures
                break
        else:
            raise AssertionError("missing state refusal")
    assert report["first_incomplete_trace"] == dict(figures=143, event=4)
    assert report["first_initial_frame_over_16k_figures"] == 145
    for name, state, event in [("state_16385", [1] * 16385, 3), ("full_rgba", [], 1),
                               ("spin", [], 2), ("stalled", [], 3)]:
        with worker(directory, "Valley", {}) as proc:
            if name == "stalled":
                proc.send_signal(signal.SIGSTOP)
            start = now()
            try:
                call(proc, state, {"Activate": event}, [])
                raise AssertionError("unexpected acceptance")
            except EOFError:
                assert name != "stalled" and proc.wait(timeout=CALL) == 1
            except TimeoutError:
                assert name == "stalled"
            report[name + "_ns"] = now() - start
    return report


def main():
    if not __debug__:
        raise RuntimeError("checks require Python assertions")
    signal.signal(signal.SIGALRM, timeout)
    with tempfile.TemporaryDirectory() as tmp:
        directory = Path(tmp)
        inventory = directory / "admissions.json"
        inventory.write_text(json.dumps([dict(app=name, kind="application", sha256=digest)
                                         for name, digest in DIGESTS.items()]))
        inventory.chmod(0o444)
        for exe, name in [(WORKER, "stock"), (OBSERVER, "observer")]:
            shutil.copy2(exe, directory / name)
        report = dict(worker_sha256=sha256((directory / "stock").read_bytes()).hexdigest(),
                      observer_sha256=sha256((directory / "observer").read_bytes()).hexdigest(),
                      packages=DIGESTS,
                      cpus=sorted(os.sched_getaffinity(0)), max_outstanding=1,
                      stock=replay(directory, False), observer=replay(directory, True),
                      refusals=faults(directory), cumulative_limit=sustain(directory))
        print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
