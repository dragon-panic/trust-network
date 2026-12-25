"""Confined worker demand, loss and live-world trials. Use only reviewed test data."""
from contextlib import contextmanager
import fcntl
from hashlib import sha256
import json
import os
from pathlib import Path
import select
import shutil
import signal
import struct
import subprocess
import sys
import tempfile
from time import monotonic_ns as now, process_time_ns
from types import SimpleNamespace

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "graphics/restricted"))
import run as lab

TILES = lab.TARGET / "tiles.tnapp"
lab.DIGESTS["Tiles"] = "4b0f24d67c32e13fd23c0284d6d1563f455117ed70673997e83ad950f7ee7748"
BINARIES = dict(stock=lab.WORKER, observer=lab.OBSERVER, resident=lab.TARGET / "observer/resident")
OPEN = {"Open": dict(available=lab.NOTES["features"], shortcuts=[], request=None)}
PAGE = 4096
UNUSED = 0xffffffff


@contextmanager
def setup():
    with tempfile.TemporaryDirectory() as tmp:
        directory = Path(tmp)
        inventory = directory / "admissions.json"
        inventory.write_text(json.dumps([dict(app=name, kind="application", sha256=digest)
                                         for name, digest in lab.DIGESTS.items()]))
        inventory.chmod(0o444)
        for name, exe in BINARIES.items():
            shutil.copy2(exe, directory / name)
        yield directory


def phase(samples):
    report = lab.summary(samples)
    return dict(turns=len(samples), longest_ns=report["longest_ns"], **report["totals"])


def pages(size):
    for offset in range(0, size, PAGE):
        yield offset, min(size - offset, PAGE)


def world(directory, size, mode):
    report = {}
    with lab.worker(directory, "Tiles", report, True, fixture=TILES,
                    binary="resident" if mode == 3 else "observer") as worker:
        checkpoint = struct.pack("<7I", size, 0, UNUSED, UNUSED, UNUSED, UNUSED, 0)
        samples = []
        host = bytearray()

        def finish(start, cpu, before):
            wall_ns = now() - start
            return dict(phase(samples), wall_ns=wall_ns, driver_cpu_ns=process_time_ns() - cpu,
                        **charges(worker, before))

        def visit(kind, offset, count, edit=UNUSED):
            nonlocal checkpoint
            data = checkpoint[:20] + struct.pack("<I", edit) + checkpoint[24:]
            if kind == 2:
                data += host[offset:offset + count]
            frame = lab.call(worker, list(data), {"Change": [kind, f"{offset},{count}"]},
                             samples, timed=True, split_pipe=True)
            assert frame["proposal"] is None and not frame["controls"]
            result = bytes(frame["state"])
            checkpoint = result[:28]
            if kind == 2 and edit != UNUSED:
                assert len(result) == 28 + count
                host[offset:offset + count] = result[28:]
            else:
                assert len(result) == 28
            return struct.unpack_from("<I", checkpoint, 4)[0]

        before = counters(worker)
        start, cpu = now(), process_time_ns()
        if mode == 2:
            pattern = bytes((i * 73 + 42) % 256 for i in range(256))
            host = bytearray(size)
            for offset, count in pages(size):
                host[offset:offset + count] = (pattern * (PAGE // 256))[:count]
        if mode == 3:
            for offset, count in pages(size):
                try:
                    visit(0, offset, count)
                except EOFError:
                    assert size == 16 << 20 and offset == 0 and worker.wait(lab.CALL) == 1
                    return dict(report, refusal="closed pipe on initial reservation")
            report["populate"] = finish(start, cpu, before)
        report.update(populate_wall_ns=now() - start, host_world_bytes=len(host))
        samples.clear()
        edits = (0, size // 2, size - 1)
        before = counters(worker)
        start, cpu = now(), process_time_ns()
        for at in edits:
            offset = at // PAGE * PAGE
            visit(mode, offset, min(size - offset, PAGE), at)
        assert struct.unpack("<7I", checkpoint)[2:] == (*edits, UNUSED, 3)
        report["sparse"] = finish(start, cpu, before)
        samples.clear()
        before = counters(worker)
        start, cpu = now(), process_time_ns()
        sums = [visit(mode, pos, count) for pos, count in pages(size)]
        report["scan"] = finish(start, cpu, before)
        # Independent expected page sums, including each edit even when all
        # three positions are in one page. Exclude verification from timings.
        for (pos, count), actual in zip(pages(size), sums, strict=True):
            expected = count // 256 * sum(range(256))
            expected += sum((i * 73 + 42) % 256 for i in range(count % 256))
            expected += sum(255 - 2 * ((at * 73 + 42) % 256)
                            for at in edits if pos <= at < pos + count)
            assert actual == expected
        report["sum"] = sum(sums)
    return report


def sweep(directory):
    runs = []
    for size in (28, 16384, 16385, 1 << 20, 8 << 20, 16 << 20):
        result = dict(world_bytes=size, checkpoint_bytes=28)
        for mode, name in enumerate(("regenerate", "pages", "resident"), 1):
            result[name] = world(directory, size, mode)
        assert result["regenerate"]["sum"] == result["pages"]["sum"]
        if size < 16 << 20:
            assert result["regenerate"]["sum"] == result["resident"]["sum"]
        else:
            assert "refusal" in result["resident"]
        runs.append(result)
    return runs


def counters(worker):
    return tuple(map(int, Path(f"/proc/{worker.pid}/schedstat").read_text().split()[:2]))


def charges(worker, before):
    cpu, wait = counters(worker)
    return dict(cpu_ns=cpu - before[0], runnable_wait_ns=wait - before[1])


def game(directory):
    report = {}
    rows = []
    state = lab.REFERENCE[-2]["state"]
    kind, a, b = lab.TRACE[-1]
    expected = lab.REFERENCE[-1]
    times = []
    with lab.worker(directory, "Valley", report) as proc, lab.renderer() as display:
        start = now()
        host = process_time_ns()
        before = counters(proc)
        while True:
            reply = lab.call(proc, state, {"Change": [kind, f"{a},{b}"]}, rows, split_pipe=True)
            batch = bytes(reply["state"][28:])
            assert reply["state"][:28] == expected["state"]
            assert sha256(batch).hexdigest() == expected["batch"]
            assert lab.draw(display, batch, rows[-1]) == expected["pixels"]
            times.append(now())
            if len(rows) == 1:
                print("ready", flush=True)
            if select.select([sys.stdin], [], [], 0)[0]:
                break
            assert now() - start < 5_000_000_000
        report.update(active=charges(proc, before), driver_cpu_ns=process_time_ns() - host,
                      wall_ns=now() - start, display=lab.resources(display),
                      longest_with_display_ns=max(r["total_ns"] + r["display_ns"] for r in rows))
    print(json.dumps(dict(report, frames=times, **lab.summary(rows))))


def edit(directory, timed):
    report = {}
    rows, refusals = [], []
    with lab.worker(directory, "Notes", report, timed) as proc:
        before = counters(proc)
        start = now()
        host = process_time_ns()
        draft = []
        for event, proposal in [(OPEN, None), *lab.NOTES["turns"][:2]]:
            frame = lab.call(proc, draft, event, rows, timed, split_pipe=True)
            assert frame["proposal"] == proposal
            draft = frame["state"]
        for n in range(256):
            value = f"Gate {n}"
            change = lab.call(proc, draft, {"Change": [7, value]}, rows, timed, split_pipe=True)
            assert change["proposal"] is None
            draft = change["state"]
            if n % 32 == 31:
                save = lab.call(proc, draft, {"Activate": 9}, rows, timed, split_pipe=True)
                assert save["proposal"] == {"SaveText": {"previous": None, "value": value}}
                reply = lab.call(proc, save["state"], {"Reply": {"Refused": "Cancelled"}},
                                 refusals, timed, split_pipe=True)
                assert reply["proposal"] is None and value.encode() in bytes(reply["state"])
                draft = reply["state"]
        report.update(active=charges(proc, before), driver_cpu_ns=process_time_ns() - host,
                      start=start, wall_ns=now() - start)
    return dict(report, changes_and_proposals=lab.summary(rows), cancellations=lab.summary(refusals))


def compete(directory):
    solo = edit(directory, False)
    with subprocess.Popen([sys.executable, "-B", __file__, "--game", str(directory)],
                          stdout=subprocess.PIPE, stdin=subprocess.PIPE) as player:
        try:
            with lab.deadline(5):
                assert player.stdout.readline() == b"ready\n"
            busy = edit(directory, False)
            out, _ = player.communicate(input=b"stop", timeout=3)
            assert player.returncode == 0
            background = json.loads(out)
            start = busy["start"]
            busy["competing_frames"] = sum(start <= t <= start + busy["wall_ns"]
                                           for t in background.pop("frames"))
            assert busy["competing_frames"] > 0
        finally:
            player.kill()
    timed = edit(directory, True)
    for trace in (solo, busy, timed):
        del trace["start"]
    return dict(solo=solo, competing=busy, competitor=background, timed_solo=timed)


def lose_editor(directory):
    # Make Notes remember an existing item. Lose the process with a review
    # pending. Pass the private draft to Open, never resume the old decision.
    report, rows = {}, []
    with lab.worker(directory, "Notes", report) as proc:
        draft = []
        for event in (OPEN, lab.NOTES["turns"][0][0], lab.NOTES["turns"][1][0],
                      {"Activate": 100}, {"Reply": {"Content": "Gate"}},
                      {"Change": [7, "Changed"]}, {"Activate": 9}):
            frame = lab.call(proc, draft, event, rows)
            draft = frame["state"]
        previous = frame["proposal"]["SaveText"]["previous"]
        assert previous == dict(token=11, schema="text/plain")
        report["before_loss"] = lab.resources(proc)
        proc.kill()
        report["exit"] = proc.wait(timeout=lab.CALL)
        assert report["exit"] == -signal.SIGKILL
    with lab.worker(directory, "Notes", report.setdefault("restart", {})) as proc:
        opened = lab.call(proc, draft, OPEN, rows)
        assert opened["proposal"] is None
        save = lab.call(proc, opened["state"], {"Activate": 9}, rows)
        assert save["proposal"] == {"SaveText": {"previous": None, "value": "Changed"}}
        report.update(previous_token=previous["token"], recovered=save["proposal"],
                      combined_calls=phase(rows))
    return report


def stalled_write(directory):
    with lab.worker(directory, "Valley", {}) as proc:
        capacity = fcntl.fcntl(proc.stdin, fcntl.F_SETPIPE_SZ, PAGE)
        proc.send_signal(signal.SIGSTOP)
        request = json.dumps([[255] * 16384, {"Activate": 3}]).encode()
        assert capacity < len(request) <= 256 * 1024
        pending = memoryview(struct.pack("<I", len(request)) + request)
        start = now()
        try:
            with lab.deadline(lab.CALL):
                # Bypass buffering so close never retries a partial request.
                while pending:
                    pending = pending[os.write(proc.stdin.fileno(), pending):]
        except TimeoutError:
            return dict(write_ns=now() - start, capacity=capacity, request_bytes=len(request))
        raise AssertionError("unexpected drain")


def main():
    if not __debug__:
        raise RuntimeError("checks require Python assertions")
    signal.signal(signal.SIGALRM, lab.timeout)
    if sys.argv[1:2] == ["--game"]:
        game(Path(sys.argv[2]))
        return
    with setup() as directory:
        binaries = {name: sha256((directory / name).read_bytes()).hexdigest() for name in BINARIES}
        report = dict(binaries=binaries, packages=lab.DIGESTS, cpus=sorted(os.sched_getaffinity(0)),
                      outstanding_per_pipe=1, contention=compete(directory),
                      loss=lose_editor(directory), worlds=sweep(directory), blocked=stalled_write(directory),
                      driver=lab.resources(SimpleNamespace(pid=os.getpid())))
        print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
