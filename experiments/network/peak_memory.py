"""Measure peak memory of a Linux CLI while its caller consumes stdout."""
from pathlib import Path
import subprocess
import tempfile
import threading


def measured(command, directory, output):
    with tempfile.TemporaryFile() as errors, subprocess.Popen(
        command, cwd=directory, stdout=subprocess.PIPE, stderr=errors
    ) as child:
        # Sample the kernel's high-water mark after exec, excluding the Python launcher.
        done = threading.Event()
        peak_kib = 0
        proc = Path("/proc") / str(child.pid)

        def sample():
            nonlocal peak_kib
            while not done.is_set():
                try:
                    if (proc / "exe").resolve(strict=True) == Path(command[0]).resolve():
                        for line in (proc / "status").read_text().splitlines():
                            if line.startswith("VmHWM:"):
                                peak_kib = max(peak_kib, int(line.split()[1]))
                except (FileNotFoundError, ProcessLookupError):
                    pass
                done.wait(0.002)

        probe = threading.Thread(target=sample)
        probe.start()
        try:
            result = output(child.stdout)
            status = child.wait()
        finally:
            done.set()
            probe.join()
        errors.seek(0)
        diagnostics = errors.read()
        if status or not peak_kib:
            raise RuntimeError(diagnostics.decode() or "no process high-water sample")
        return result, diagnostics, peak_kib
