"""Time the ordinary A2UI terminal on two pipes and a pseudo-terminal."""
from contextlib import ExitStack
from pathlib import Path
import json
import os
import shutil
import statistics
import sys
import tempfile
import time

sys.path.insert(0, str(Path("runtime/tn-app/tests").resolve()))
from terminal import Terminal

BINARY = Path("target/debug/applications/tn-app-text")
EXTRA = [Path("target/graphics/release/live"), Path("experiments/graphics/live.py"),
         Path("target/graphics/valley.pkg"), Path("target/graphics/chart.pkg")]
MILLS = json.loads(Path("guest-kit/compat/a2ui/graphics/text.json").read_bytes())


def first_frame(binary):
    with ExitStack() as stack:
        reader, send = os.pipe()
        receive, writer = os.pipe()
        for fd in reader, send, receive, writer:
            stack.callback(os.close, fd)
        data = json.dumps(MILLS).encode() + b"\n"
        assert os.write(send, data) == len(data)
        start = time.monotonic_ns()
        with Terminal(binary, "a2ui", "--input", str(reader), "--output", str(writer),
                      pass_fds=(reader, writer)) as tty:
            tty.frame(None, "Ridge windmill", "Watermill at the ford")
            elapsed = (time.monotonic_ns() - start) / 1e6
            tty.exit(b"\x04")
        return elapsed


with tempfile.TemporaryDirectory() as root:
    times = {"terminal": [], "with_optional_files": []}
    sizes = {}
    for name in times:
        folder = Path(root) / name
        folder.mkdir()
        shutil.copy(BINARY, folder / "tn-app")
        if name == "with_optional_files":
            for path in EXTRA:
                shutil.copy(path, folder / path.name)
        sizes[name] = sum(p.stat().st_size for p in folder.iterdir())
    for i in range(30):
        for name in (list(times) if i % 2 else reversed(times)):
            times[name].append(first_frame(Path(root) / name / "tn-app"))
    print(json.dumps({name: {"bytes": sizes[name], "median_ms": statistics.median(values),
                            "p95_ms": sorted(values)[28], "launches": len(values)}
                      for name, values in times.items()}, indent=2))
