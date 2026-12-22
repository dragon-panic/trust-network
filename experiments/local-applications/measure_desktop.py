"""Measure Home, opening Player, and 100 confirmed selections on an installed host."""
import json
import math
import os
from pathlib import Path
import platform
import re
import statistics
import sys
import tempfile
import time

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "applications/tn-app/tests"))
from terminal import Terminal


def stats(values):
    return dict(median=round(statistics.median(values), 4),
                p95=round(sorted(values)[math.ceil(0.95 * len(values)) - 1], 4),
                maximum=round(max(values), 4))


def processes(host):
    workers = Path(f"/proc/{host}/task/{host}/children").read_text().split()
    return [host, *workers]


def resident(pids, name):
    def kib(pid):
        data = Path(f"/proc/{pid}/status").read_text()
        return int(re.search(rf"^{name}:\s+(\d+) kB", data, re.MULTILINE)[1])
    return sum(map(kib, pids))


def cpu_ns(pid):
    return int(Path(f"/proc/{pid}/schedstat").read_text().split()[0])


def exercise(bindir, root):
    # The two input descriptors are never played. Listing only inspects metadata.
    films = []
    for name in ("first", "second"):
        film = root / name
        film.touch()
        films.extend(["--film", film, "4"])
    home, opened, selections, peaks, idle, first = [], [], [], [], [], []
    for trial in range(20):
        args = [bindir / "tn-app", "--profile", root / str(trial),
                "--shortcut", "Player", *films]
        start = time.monotonic_ns()
        with Terminal(*args) as term:
            term.frame(None, "> Player")
            home.append((time.monotonic_ns() - start) / 1e6)
            pid = term.child.pid
            initial = processes(pid)
            first.append(resident(initial, "VmHWM"))
            term.frame(b"\r", "Browse recordings")
            term.frame(b"\r", "Host approval")
            term.frame(b"y", "> * 1", "Local film 2")
            opened.append((time.monotonic_ns() - start) / 1e6)
            pids = processes(pid)
            peaks.append(resident(pids, "VmHWM"))
            idle.append(resident(pids, "VmRSS"))
            if trial == 19:
                before = list(map(cpu_ns, pids))
                start = time.monotonic_ns()
                time.sleep(3)
                elapsed = time.monotonic_ns() - start
                cpu = [round(100 * (cpu_ns(p) - b) / elapsed, 5) for p, b in zip(pids, before)]
                for index in range(100):
                    start = time.monotonic_ns()
                    term.frame(b"\x1b[A" if index % 2 else b"\t")
                    term.frame(b"\r", "> * 1" if index % 2 else "> * 2")
                    selections.append((time.monotonic_ns() - start) / 1e6)
                assert processes(pid) == pids
            term.exit(b"\x04")
    return dict(kernel=platform.release(), logical_cpus=len(os.sched_getaffinity(0)),
                launches=20, selections=100, idle_seconds=3,
                home_workers=len(initial)-1, list_workers=len(pids)-1,
                home_ms=stats(home), approved_list_ms=stats(opened),
                selection_ms=stats(selections), idle_cpu_percent=cpu,
                home_peak_kib=stats(first), list_peak_kib=stats(peaks), idle_rss_kib=stats(idle))


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as work:
        print(json.dumps(exercise(Path(sys.argv[1]).resolve(), Path(work)), indent=2))
