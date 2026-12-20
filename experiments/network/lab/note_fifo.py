"""Orchestrate the note roles over private pipes inside the offline test guest."""
from contextlib import contextmanager
import json
import os
from pathlib import Path
import select
import signal
import subprocess
import sys
import tempfile
import time

import check
import note


@contextmanager
def role(root, name, programs, reader, trial):
    work = root / name
    work.mkdir(mode=0o700)
    with subprocess.Popen([sys.executable, "-ISB", Path(note.__file__).resolve(), name,
                           programs, reader, trial], cwd=work, start_new_session=True,
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE, bufsize=0) as child:
        try:
            yield child
            if child.wait(timeout=15):
                raise RuntimeError(f"{name} failed")
        finally:
            if child.poll() is None:
                os.killpg(child.pid, signal.SIGKILL)


def receive(child):
    if not select.select([child.stdout], [], [], 45)[0]:
        raise TimeoutError("note role stalled")
    line = child.stdout.readline(32768)
    if not line.endswith(b"\n"):
        raise ValueError("missing or oversized message")
    return json.loads(line)


def send(child, value):
    data = json.dumps(value).encode() + b"\n"
    if child.stdin.write(data) != len(data):
        raise RuntimeError("short message")


def trial(programs, reader, intervention="withdraw"):
    rows = []
    with tempfile.TemporaryDirectory() as root, \
            role(Path(root), "host", programs, reader, intervention) as host, \
            role(Path(root), "laptop", programs, reader, intervention) as laptop:
        send(laptop, receive(host))
        send(host, receive(laptop))
        for stage in ("enrolled", "directory", "storage", "lookup", "granted", "withdrawn", "restart"):
            owner = receive(host)
            if owner["stage"] != stage:
                raise ValueError("owner out of sequence")
            send(laptop, stage)
            result = receive(laptop)
            if result["stage"] != stage:
                raise ValueError("reader out of sequence")
            send(host, stage)
            rows.append(dict(stage=stage, owner=owner["checks"], reader=result["checks"]))
    return rows


def timeout(*_):
    raise TimeoutError("signed note trial exceeded two minutes")


def main():
    if len(sys.argv) == 1:
        # The experiment launcher builds the workspace binaries in its private target.
        subprocess.run(["cargo", "build", "--offline", "--locked", "-p", "trust-tests",
                        "--example", "note-reader"], check=True)
        programs = Path("target/debug").resolve()
        reader = programs / "examples/note-reader"
    else:
        programs, reader = map(Path, sys.argv[1:])
    signal.signal(signal.SIGALRM, timeout)
    signal.alarm(120)
    started = time.monotonic_ns()
    digests = note.artifacts(programs) if "TN_TEST_BIN" in os.environ else None
    rows = trial(programs, reader)
    elapsed_ms = (time.monotonic_ns() - started) // 1_000_000
    check.verify_note(rows, network=False)
    if digests is not None:
        print("tn-note", json.dumps(dict(fifo=True, digests=digests, trace=rows, elapsed_ms=elapsed_ms)))
    else:
        print(f"FIFO note trial from source took {elapsed_ms} ms")
        altered = trial(programs, reader, "omit")
        withdrawn = next(row for row in altered if row["stage"] == "withdrawn")
        if dict(withdrawn["reader"])["live"] != "allowed":
            raise RuntimeError("missing second success in withdrawal control")
        try:
            check.verify_note(altered, network=False)
        except ValueError as error:
            if str(error) != "unexpected reader live at withdrawn":
                raise
            print("Rejected the live second success without withdrawal")
        else:
            raise RuntimeError("accepted missing withdrawal")


if __name__ == "__main__":
    main()
