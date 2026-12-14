"""Exercise the signed developer path. The test key alone cannot enable new code."""
from pathlib import Path
import shutil
import struct
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
from sign import FIXTURES, package

sys.path.insert(0, str(FIXTURES.parents[2] / "applications/tn-app/tests"))
from terminal import Terminal

host = Path(sys.argv[1]).resolve() / "tn-app"
component = (FIXTURES / "list.wasm").read_bytes()
release = (FIXTURES / "list.tnapp").read_bytes()
assert release == package(component, "List")

with tempfile.TemporaryDirectory() as tmp:
    work = Path(tmp)
    path = work / "package"
    args = [host, "--signed", path]

    def lines(data, commands=b"quit\n"):
        path.write_bytes(data)
        return subprocess.run([*args, "--line"], input=commands, capture_output=True,
                              env={}, cwd=work, timeout=5)

    result = lines(release, b"select 2\nplay\nyes\ntick 12\npause\nresume\nstop\nquit\n")
    assert not result.returncode and not result.stderr
    assert b"List | Test key" in result.stdout and b"Paused 00:12" in result.stdout
    assert b"Stopped    Starts 1" in result.stdout
    with Terminal(*args) as terminal:
        terminal.frame(None, "List | Test key")
        terminal.frame(b"2", "> 2  The ferry")
        terminal.frame(b"\r", "Host approval")
        path.write_bytes(b"replaced after inspection")
        terminal.frame(b"r", "List | Test key", "New source revision")
        terminal.frame(b"y", "Choose Play first", "Starts 0")
        terminal.frame(b"\r", "Host approval")
        terminal.frame(b"y", "Playing", "Starts 1")
        terminal.exit(b"q")

    # A marker verifies that all loader failures precede process startup.
    args[0] = work / "tn-app"
    shutil.copy(host, args[0])
    sibling = work / "tn-worker"
    marker = work / "started"
    sibling.write_text(f"#!/usr/bin/python3\nopen({str(marker)!r}, 'w').close()\n")
    sibling.chmod(0o700)
    for invalid in (release[:60], release[:-1], release + b"extra", release[:-1] + b"!",
                    b"x" * 1100000, bytes(64) + struct.pack("<I", 4097) + bytes(4097),
                    package(b"\x7fELF", "List"), package(b"\0asm\1\0\0\0", "List"),
                    package(component, "List", interface="tn:local/application@1.0.0"),
                    package(component, "List", state="view-2"),
                    package(component, "List", features=["spend"]),
                    package(component, "List", additional=True),
                    package(component, "bad\x1b[2J")):
        failed = lines(invalid)
        assert failed.returncode and not failed.stdout and not marker.exists()
        assert len(failed.stderr) < 100 and b"\x1b" not in failed.stderr
    for invalid in (package(component, "List", seed=b"?" * 32), bytes(64) + release[64:],
                    release.replace(b'"List"', b'"Lost"', 1)):
        failed = lines(invalid)
        assert failed.returncode and not failed.stdout and not marker.exists()
        assert b"Unverified publisher" in failed.stderr

    # An ordinary baseline worker cannot acknowledge restriction. No guest
    # bytes may be sent in response to this startup marker.
    sibling.write_text(f"""#!/usr/bin/python3
import os
os.write(1, b'TNA1')
if os.read(0, 1):
    open({str(marker)!r}, 'w').close()
""")
    failed = lines(release)
    assert failed.returncode and not failed.stdout and not marker.exists()

    args[0] = host
    # A valid component with an extra empty custom section is still unapproved.
    other = package(component + b"\0\1\0", "List")
    failed = lines(other)
    assert failed.returncode and not failed.stdout and b"release refused" in failed.stderr
    print("Signed release opened in both interfaces. Unknown publisher, altered release,"
          " unsupported declarations, unapproved code and wrong worker refused.")
