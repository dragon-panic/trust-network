"""Compare clean native, component and interpreter release builds on one Linux host."""
import json
import math
import os
from pathlib import Path
import platform
import pty
import re
import select
import statistics
import subprocess
import sys
import tempfile
import termios
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
MODES = ("signed",) if sys.argv[1:] == ["--signed"] else ("line", "tui", "component", "interpreter")
RELEASE = HERE / "fixtures/list.tnapp"
LOCKED = ["--locked", "--offline"]


def output(*args):
    return subprocess.check_output(args, cwd=ROOT, text=True).strip()


def build(mode, target):
    component = mode in ("component", "interpreter", "signed")
    host_features = {"line": [], "tui": ["tui"], "signed": ["tui,signed"]}.get(mode, ["tui,component"])
    commands = [["--manifest-path", "Cargo.toml", "-p", "tn-app", "--no-default-features"]]
    if host_features:
        commands[0].extend(["--features", *host_features])
    if component:
        commands.append(["--manifest-path", HERE / "Cargo.toml", "-p", "tn-worker",
                         "--no-default-features", "--features", "restricted" if mode == "signed" else mode])
    # Keep these two workspaces' products in separate directories, just as
    # they are when the worker is installed beside an existing application.
    start = time.monotonic()
    for i, args in enumerate(commands):
        subprocess.run(["cargo", "build", *LOCKED, "--release", "--quiet", *args,
                        "--target-dir", target / str(i)], check=True, cwd=ROOT)
    elapsed = time.monotonic() - start
    bindir = target / "0/release"
    files = [bindir / "tn-app"]
    if component:
        worker = bindir / "tn-worker"
        os.link(target / "1/release/tn-worker", worker)
        files.append(worker)
    libs = set()
    for exe in files:
        libs.update(Path(s).resolve() for s in re.findall(r"(/\S+) \(0x", output("ldd", exe)))
    packages = set()
    for args in commands:
        tree = output("cargo", "tree", *LOCKED, *args, "--edges", "normal,build",
                      "--prefix", "none", "--format", "{p}")
        packages.update(" ".join(line.split()[:2]) for line in tree.splitlines()[1:])
    if mode == "signed":
        files.append(RELEASE)
    sizes = {p.name: p.stat().st_size for p in files + sorted(libs)}
    return bindir, dict(build_seconds=round(elapsed, 3), installed_bytes=sum(sizes.values()),
                        files=sizes, dependencies=len(packages)), packages


def stats(values):
    return dict(median=round(statistics.median(values), 4),
                p95=round(sorted(values)[math.ceil(0.95 * len(values)) - 1], 4),
                maximum=round(max(values), 4))


def read_frame(fd, line, expected):
    frame = b""
    end = time.monotonic() + 5
    while not (frame.endswith(b"\n") and b"Host  |  " in frame if line else
               b"\x1b[16;1H" in frame and frame.endswith(b"\x1b[0m")):
        remaining = end - time.monotonic()
        if remaining <= 0 or not select.select([fd], [], [], remaining)[0]:
            raise TimeoutError("missing frame")
        chunk = os.read(fd, 8192)
        if not chunk:
            raise EOFError("incomplete frame")
        frame += chunk
    assert expected in frame and b"Ready" in frame and b"Starts 0" in frame, frame


def resident(pid, name):
    data = Path(f"/proc/{pid}/status").read_text()
    return int(re.search(rf"^{name}:\s+(\d+) kB", data, re.MULTILINE)[1])


def cpu_ns(pid):
    return int(Path(f"/proc/{pid}/schedstat").read_text().split()[0])


def exercise(bindir, mode):
    line = mode == "line"
    component = mode in ("component", "interpreter", "signed")
    args = [bindir / "tn-app"]
    if mode == "signed":
        args.extend(["--signed", RELEASE])
    elif component:
        args.append("--component")
    args.append("--line" if line else "--tui")
    launches, selections, peaks, idle = [], [], [], []
    for trial in range(20):
        if line:
            source = subprocess.PIPE
        else:
            master, source = pty.openpty()
            termios.tcsetwinsize(source, (16, 80))
        start = time.monotonic_ns()
        child = subprocess.Popen(args, stdin=source, stdout=source)
        try:
            reader, writer = (child.stdout.fileno(), child.stdin.fileno()) if line else (master, master)
            read_frame(reader, line, b"> 1  Night screening")
            launches.append((time.monotonic_ns() - start) / 1e6)
            pid = child.pid
            workers = Path(f"/proc/{pid}/task/{pid}/children").read_text().split()
            assert len(workers) == int(component)
            pids = [pid, *workers]
            peaks.append(sum(resident(p, "VmHWM") for p in pids))
            idle.append(sum(resident(p, "VmRSS") for p in pids))
            if trial == 19:
                before = [cpu_ns(p) for p in pids]
                start = time.monotonic_ns()
                time.sleep(3)
                elapsed = time.monotonic_ns() - start
                cpu = [round(100 * (cpu_ns(p) - b) / elapsed, 5) for p, b in zip(pids, before)]
                for index in range(100):
                    row = b"1" if index % 2 else b"2"
                    command = b"select " + row + b"\n" if line else row
                    start = time.monotonic_ns()
                    os.write(writer, command)
                    read_frame(reader, line, b"> " + row + b"  ")
                    selections.append((time.monotonic_ns() - start) / 1e6)
            os.write(writer, b"quit\n" if line else b"q")
            assert child.wait(timeout=5) == 0
        finally:
            child.kill()
            child.wait()
            if line:
                child.stdin.close()
                child.stdout.close()
            else:
                os.close(master)
                os.close(source)
    return dict(launch_ms=stats(launches), selection_ms=stats(selections),
                idle_cpu_percent=cpu, first_frame_peak_kib=stats(peaks), idle_rss_kib=stats(idle))


def main():
    cpu = next(s.split(":", 1)[1].strip() for s in Path("/proc/cpuinfo").read_text().splitlines()
               if s.startswith("model name"))
    data = dict(cpu=cpu, logical_cpus=len(os.sched_getaffinity(0)), kernel=platform.release(),
                rustc=output("rustc", "-V"), cargo=output("cargo", "-V"),
                cache="fresh build directories, local registry, warm filesystem, no engine cache",
                launches=20, selections=100, idle_seconds=3, results={})
    (ROOT / "target").mkdir(exist_ok=True)
    for mode in MODES:
        with tempfile.TemporaryDirectory(dir=ROOT / "target") as tmp:
            print("Measuring", mode, file=sys.stderr, flush=True)
            bindir, result, packages = build(mode, Path(tmp))
            if mode == "tui":
                native = packages
            elif mode == "signed":
                subprocess.run([sys.executable, HERE / "signed.py", bindir],
                               check=True, stdout=sys.stderr)
            elif mode in ("component", "interpreter"):
                result["added_over_tui"] = len(packages - native)
                subprocess.run([sys.executable, HERE / "verify.py", bindir],
                               check=True, stdout=sys.stderr)
            result.update(exercise(bindir, mode))
            data["results"][mode] = result
            print(result, file=sys.stderr, flush=True)
    print(json.dumps(data, indent=2))


if __name__ == "__main__":
    main()
