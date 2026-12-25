"""Warm-cache terminal startup, separate installation bytes, idle host threads."""
from pathlib import Path
import json
import os
import statistics
import subprocess
import time

from live import Link

BIN = Path("target/graphics/release")
TRIAL = BIN / "trial"
HERE = Path(__file__).resolve().parent
TEXT = Path("target/debug/applications/tn-app-text")
GAME = HERE / "fixtures/valley.pkg"
CHART = HERE / "fixtures/chart.pkg"


def startup(*args):
    samples = []
    for _ in range(30):
        start = time.monotonic_ns()
        subprocess.run(args, check=True, stdout=subprocess.DEVNULL, timeout=5)
        samples.append((time.monotonic_ns() - start) / 1e6)
    return {"median_ms": statistics.median(samples), "p95_ms": sorted(samples)[28]}


def counters(pid):
    threads = Path(f"/proc/{pid}/task")
    cpu = switches = 0
    for thread in threads.iterdir():
        ns, _, changes = map(int, (thread / "schedstat").read_text().split())
        cpu += ns
        switches += changes
    return {"thread_cpu_ns": cpu, "times_scheduled": switches}


def idle(name, package):
    start = time.monotonic_ns()
    link = Link(BIN / "live", package)
    try:
        first = (time.monotonic_ns() - start) / 1e6
        if name == "paused":
            link.send("pause")
        elif name == "background":
            link.send("blur")
        assert not link.status["ticks"]
        time.sleep(.1)
        before = counters(link.child.pid)
        time.sleep(1)
        after = counters(link.child.pid)
        return dict(first_pixels_ms=first, **{k: v-before[k] for k, v in after.items()})
    finally:
        link.close()


print(json.dumps({
    "cpu": next(line.split(":")[1].strip() for line in Path("/proc/cpuinfo").read_text().splitlines()
                if line.startswith("model name")),
    "logical_cpus": len(os.sched_getaffinity(0)), "kernel": os.uname().release,
    "bytes": {path.name: path.stat().st_size for path in [TEXT, BIN / "live", TRIAL, GAME, CHART]},
    "text_help": startup(TEXT, "--help"), "chart_text": startup(TRIAL, "text", CHART),
    "idle_seconds": 1, "static": idle("static", CHART),
    "static_map": idle("static_map", Path("target/graphics/static.pkg")),
    "paused": idle("paused", GAME), "background": idle("background", GAME)
}, indent=2))
