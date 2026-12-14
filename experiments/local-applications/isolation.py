"""Use tn-ipc-test experiment. The test needs working Unix sockets before confinement."""
import os
from pathlib import Path
import select
import struct
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
BUILD = ROOT / "target/tn-confined"
BINS = BUILD / "release"


def build(manifest, name, feature):
    subprocess.run(["cargo", "build", "--offline", "--locked", "--release",
                    "--manifest-path", manifest, "--target-dir", BUILD,
                    "-p", name, "--features", feature], check=True, cwd=ROOT)


def check_policy(tmp, media):
    probe = Path(tmp) / "probe"
    subprocess.run(["cc", "-Wall", "-Wextra", "-Werror", *(["-DTN_MEDIA"] if media else []),
                    HERE / "worker/probe.c",
                    HERE / "worker/policy.c", "-lseccomp", "-o", probe], check=True)
    canary = Path(tmp) / "private"
    canary.write_bytes(b"AA")
    with canary.open("rb") as inherited:
        fd = inherited.fileno()
        result = subprocess.run([probe, canary, str(fd)], pass_fds=[fd], input=b"B",
                                capture_output=True, timeout=5)
        assert result.returncode == 0 and result.stdout == b"confined", result
        assert result.stderr == (b"pcm" if media else b"")
    print("Media" if media else "Wasm", "worker policy blocked file, inherited input, Unix socket, process and excess mapping",
          flush=True)

with tempfile.TemporaryDirectory() as tmp:
    check_policy(tmp, False)
    check_policy(tmp, True)

build(ROOT / "Cargo.toml", "tn-app", "signed")
build(HERE / "Cargo.toml", "tn-worker", "restricted")
# A file in place of the dedicated input pipe must fail before processing even an empty stream.
with open("/dev/null", "rb") as invalid:
    failed = subprocess.run([BINS / "tn-worker"], stdin=invalid, capture_output=True, timeout=5)
    assert failed.returncode != 0 and not failed.stdout
# Verify that the actual worker added a filter, even under the IPC launcher.
def status(pid):
    fields = Path(f"/proc/{pid}/status").read_text().splitlines()
    return dict(line.split(":", 1) for line in fields)


parent = status("self")
worker = subprocess.Popen([BINS / "tn-worker"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          stderr=subprocess.DEVNULL, env={}, cwd="/")
try:
    payload = b'[null,{"Open":[[{"id":1,"label":"A","item":1,"seconds":3}],"List"]}]'
    worker.stdin.write(struct.pack("<I", len(payload)) + payload)
    worker.stdin.flush()
    assert select.select([worker.stdout], [], [], 10)[0]
    assert worker.stdout.read(4) == b"TNA1"
    assert len(worker.stdout.read(4)) == 4
    observed = status(worker.pid)
    assert int(observed["Seccomp_filters"]) == int(parent["Seccomp_filters"]) + 1
    assert int(observed["NoNewPrivs"]) == 1 and int(observed["CapEff"], 16) == 0
    assert os.getsid(worker.pid) == worker.pid
    print("Worker entered a new session and installed an additional filter", flush=True)
finally:
    worker.kill()
    worker.wait()

subprocess.run([sys.executable, HERE / "verify.py", BINS], check=True)
subprocess.run([sys.executable, HERE / "signed.py", BINS], check=True)
