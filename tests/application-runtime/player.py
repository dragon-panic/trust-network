"""Replay approved recordings across worker restarts and reject changed packages."""
import json
from pathlib import Path
import struct
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "experiments/local-applications"))
from sign import FIXTURES, package


def frame(data):
    return struct.pack("<I", len(data)) + data


def rows():
    return [dict(target=dict(token=token, schema="video/webm"), label=name)
            for token, name in [(2**63 + 513, "The ferry"), (7, "Night screening")]]


def replay(worker, stem):
    data = (FIXTURES / f"{stem}.tnapp").read_bytes()
    service = stem == "screenings"
    available = ["Presentation", "Recordings"] + (["Screening"] if service else [])
    events = [dict(Open=dict(available=available, request=None, shortcuts=[])),
              dict(Activate=1), dict(Reply=dict(Entries=rows())), dict(Activate=2),
              dict(Reply=dict(Refused="Denied")), dict(Activate=101), dict(Activate=2),
              dict(Reply=dict(Completed=None))]
    if service:
        for i in range(3, 7):
            events.extend([dict(Activate=i), dict(Reply=dict(Content="Receipt"))])
    events.extend([dict(Activate=1), dict(Reply=dict(Entries=rows()[::-1])), dict(Activate=2)])

    def run(requests, malformed=False):
        response = subprocess.run([worker, "--load"], env={}, input=frame(data) + requests,
                                  capture_output=True, timeout=6)
        assert response.stdout.startswith(b"TNR2TNA1")
        assert bool(response.returncode) == malformed
        return response.stdout[8:]

    # Start an empty worker per event. Replaying the whole stream must
    # yield the same bytes and token bindings as the isolated invocations.
    state, stream, expected = [], bytearray(), bytearray()
    target = None
    for event in events:
        request = frame(json.dumps([state, event]).encode())
        stream.extend(request)
        response = run(request)
        assert 0 < len(response) - 4 == struct.unpack_from("<I", response)[0] <= 256 * 1024
        expected.extend(response)
        result = json.loads(response[4:])["Ok"]
        state = result["state"]
        assert len(state) <= 16384
        activation = event.get("Activate")
        proposal = None
        if "Entries" in event.get("Reply", {}):
            entries = event["Reply"]["Entries"]
            target = entries[0]["target"]
            for i, row in enumerate(entries):
                mark = "*" if not i else " "
                assert dict(Button=[100+i, f'{mark} {i+1}  {row["label"]}']) in result["controls"]
        if activation == 1:
            proposal = "Recordings"
        elif activation == 101:
            target = entries[1]["target"]
        elif activation == 2:
            proposal = dict(Present=target)
        elif activation in range(3, 7):
            action = ["Quote", "Admit", "Status", "Reconcile"][activation-3]
            proposal = dict(Screening=dict(action=action, target=target))
        assert result["proposal"] == proposal, (event, result)
    assert run(stream) == expected and run(stream) == expected
    for malformed in [b"\0", struct.pack("<I", 262145), frame(b"{}"), frame(b"["),
                      frame(json.dumps([[0] * 16385, events[0]]).encode())]:
        assert not run(malformed, malformed=True)
    print(stem, len(events), "events identical across sessions and isolated turns")


def alterations(home, path):
    component = (FIXTURES / "player.wasm").read_bytes()
    release = (FIXTURES / "player.tnapp").read_bytes()
    declaration = json.loads((FIXTURES / "player.json").read_bytes())
    fields = {k: v for k, v in declaration.items() if k not in
              ("app", "publisher", "length", "sha256")}

    def signed(data=component, name="Player", **extra):
        return package(data, name, **(fields | extra))

    assert release == signed()
    for data in (release[:60], release[:-1], release + b"extra", release[:-1] + b"!",
                 b"x" * 1100000, bytes(64) + struct.pack("<I", 4097) + bytes(4097),
                 signed(b"\x7fELF"), signed(b"\0asm\1\0\0\0"),
                 signed(interface="tn:host-trial@99.0.0"), signed(world="different"),
                 signed(state=""), signed(optional=["navigation"]), signed(additional=True),
                 signed(name="bad\x1b[2J"), bytes(64) + release[64:],
                 release.replace(b'"Player"', b'"Placer"', 1)):
        path.write_bytes(data)
        result = subprocess.run([home / "tn-app", "releases", "inspect", path],
                                capture_output=True, timeout=5, env={})
        assert result.returncode and not result.stdout and b"\x1b" not in result.stderr
    # These are valid signatures. Only the exact operator approval can launch one.
    for data in (signed(seed=b"?"*32), signed(features=["spend"]), signed(state="private-2"),
                 signed(component + b"\0\1\0")):
        path.write_bytes(data)
        result = subprocess.run([home / "tn-app", "releases", "preview", path],
                                capture_output=True, timeout=5, env={})
        assert result.returncode and not result.stdout
        refusal = subprocess.run([home / "tn-worker", "--load"], input=frame(data),
                                 capture_output=True, timeout=5, env={})
        assert refusal.returncode and refusal.stdout == b"TNR2"
    print("Malformed packages rejected. Publisher, declaration and component replacements refused.")


if __name__ == "__main__":
    home = Path(sys.argv[1]).resolve()
    for stem in ("player", "screenings"):
        replay(home / "tn-worker", stem)
    with tempfile.TemporaryDirectory() as tmp:
        alterations(home, Path(tmp) / "package")
