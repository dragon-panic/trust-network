"""Check the actual tn get worker, including failures while its parent holds the channel."""
from hashlib import sha256
import json
import os
from pathlib import Path
import select
import signal
from statistics import median
import subprocess
import tempfile
import time

from desktop_lab import BIN, require_offline
from participants import install, note


def status(pid):
    return dict(line.split(":", 1) for line in Path(f"/proc/{pid}/status").read_text().splitlines())


def until(condition):
    end = time.monotonic() + 5
    while not (value := condition()):
        assert time.monotonic() < end, "worker lifecycle timeout"
        time.sleep(.01)
    return value


def startup():
    command = [BIN / "tn", "--tn-inline-worker"]
    invalid = subprocess.run(command, stdin=subprocess.DEVNULL, capture_output=True, timeout=5)
    assert invalid.returncode and not invalid.stdout
    times = []
    for _ in range(5):
        before = time.monotonic_ns()
        with subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                              stderr=subprocess.DEVNULL, cwd="/", env={}) as worker:
            assert select.select([worker.stdout], [], [], 5)[0]
            assert worker.stdout.read(8) == b"\x04\0\0\0TNG1"
            times.append((time.monotonic_ns() - before) / 1e6)
            # An oversized command must fail before a body is provided.
            worker.stdin.write(b"\xff" * 4)
            worker.stdin.flush()
            assert worker.wait(timeout=5) != 0 and not worker.stdout.read()
    print(f"tn worker median launch to confined handshake {median(times):.2f} ms", flush=True)


def capture(app, *args, status=0, stdout=subprocess.PIPE, **env):
    result = subprocess.run(["tn", "-o", "json", *args, "--activity"], cwd=app.root,
                            env=dict(app.env, **env), stdout=stdout, stderr=subprocess.PIPE, timeout=10)
    assert result.returncode == status, (result.returncode, result.stderr[-700:])
    for secret in [b"Meet at the orchard", b"Bring the spare key", b"private-draft",
                   os.fsencode(app.root), b"outside circuit limit", b"local policy"]:
        assert secret not in result.stderr
    for day in [b"Friday", b"Saturday"]:
        key = sha256(day)
        assert key.hexdigest().encode() not in result.stderr
        assert json.dumps(list(key.digest()), separators=(",", ":")).encode() not in result.stderr
    snapshot = json.loads(result.stderr)
    events = snapshot["events"]
    assert not snapshot["truncated"]
    if "TN_TEST_ACTIVITY_FULL" in env:
        assert snapshot["gaps"] and not events
    else:
        assert not snapshot["gaps"] and events[0]["detail"] == "Action"
        assert all(e["source"] == "Cli" and e["guest"] is None and
                   e["session"] == events[0]["session"] and e["action"] == events[0]["sequence"]
                   for e in events)
    return result.stdout, events


def sent(events, operation):
    return [e for e in events if e["operation"] == operation and "Sent" in e["detail"]]


def outcome(events, operation, status):
    return any(e["operation"] == operation and e["detail"] == {"Outcome": status} for e in events)


def observed_commands(app, address, reference, introductions):
    for mode in [(), ("--limited",), ("--confined",)]:
        before = introductions()
        result, events = capture(app, "get", address, *mode)
        assert result == reference
        assert len(sent(events, "SignIntroduction")) == introductions() - before == 2
        assert not sent(events, "SignRecord") and not sent(events, "Submit")
        for operation in ["Resolve", "ResolveCollection", "Read", "Output"]:
            assert len(sent(events, operation)) == 1, operation
        assert outcome(events, "Output", "Acknowledged")
        assert sum(e["operation"] == "OpenLimited" and e["detail"] == "Attempted"
                   for e in events) == (2 if mode else 0)
        admitted = [e for e in events if e["detail"] == {"Authority": "Admitted"}]
        assert [e["operation"] for e in admitted] == (["ResolveCollection", "Read", "Output"] if mode else [])
        for ceiling in admitted:
            call, = sent(events, ceiling["operation"])
            assert ceiling["sequence"] < call["sequence"] and ceiling["scope"] == call["scope"]
            if ceiling["attempt"] is not None:
                assert ceiling["recipient"] == call["recipient"]
                assert any(e["detail"] == {"Authority": "Requested"} and
                           e["attempt"] == ceiling["attempt"] and e["operation"] == ceiling["operation"]
                           for e in events)
        if mode == ("--confined",):
            closed = next(e for e in events if e["operation"] == "Close" and
                          "Irs" in e["recipient"] and e["detail"] == {"Outcome": "Stopped"})
            launch = next(e for e in events if e["operation"] == "Launch" and e["detail"] == "Attempted")
            assert closed["sequence"] < launch["sequence"] < sent(events, "Read")[0]["sequence"]
            assert outcome(events, "Cleanup", "Stopped")
    result, _ = capture(app, "get", address, "--confined", TN_TEST_ACTIVITY_FULL="1")
    assert result == reference

    (app.root / "private-draft").write_text("Bring the spare key")
    result, events = capture(app, "put", address, "private-draft", "--schema", "personal/note/1",
                             "--expected", "1")
    assert json.loads(result)["revision"] == 2
    assert not sent(events, "Read")
    assert [e["operation"] for e in events if e["operation"] in ("Describe", "SignRecord", "Submit")
            and "Sent" in e["detail"]] == ["Describe", "SignRecord", "Submit"]
    accepted, = [e["detail"]["Accepted"] for e in events if "Accepted" in e["detail"]]
    assert accepted["revision"] == 2 and bytes(accepted["digest"]).hex() == json.loads(result)["digest"]
    assert app.tn("get", address)["revision"] == 2
    before = introductions()
    result, events = capture(app, "put", address, "private-draft", "--schema", "personal/note/1",
                             "--expected", "1", "--limited")
    assert json.loads(result)["revision"] == 2
    assert len(sent(events, "SignIntroduction")) == introductions() - before == 2
    assert len(sent(events, "OpenLimited")) == 2
    assert not sent(events, "Describe") and not sent(events, "List")
    assert [e["operation"] for e in events if e["operation"] in ("SignRecord", "Submit")
            and "Sent" in e["detail"]] == ["SignRecord", "Submit"]
    assert [e["detail"]["Accepted"] for e in events if "Accepted" in e["detail"]] == [accepted]
    print("Read modes, two introductions, and an item-only retry of the signed put checked.",
          flush=True)


def trial(app):
    address = note(app, "mira", "home", "Meet at the orchard")
    saturday = "notes/" + sha256(b"Saturday").hexdigest()
    (app.root / "entry").write_text("Bring the spare key")
    app.tn("put", saturday, "entry", "--schema", "personal/note/1", "--expected", "0")
    args = ["tn", "get", address, "--confined"]
    audit = app.home / "audit.jsonl"

    def introductions():
        return sum(json.loads(row)["operation"] == "connect" for row in audit.read_bytes().splitlines())

    def attempt(fault=None, **kwargs):
        env = dict(app.env)
        if fault:
            env["TN_TEST_GET"] = fault
        return subprocess.run(args, env=env, cwd=app.root, stderr=subprocess.PIPE,
                              timeout=8, **{"stdout": subprocess.PIPE, **kwargs})

    # Each denied local operation prevents both introductions.
    policy = app.home / "limited-get.json"
    required = dict(resolve_collection=True, read_item=True, write_stdout=True)
    before = audit.read_bytes()
    for name in required:
        policy.write_text(json.dumps({**required, name: False}))
        result = attempt()
        assert result.returncode == 1 and not result.stdout and b"local policy" in result.stderr
        out, events = capture(app, "--context", "mira@home", "get", address, "--confined", status=1)
        assert not out and not any("Sent" in e["detail"] for e in events)
        assert any(e["detail"] == {"Permission": {"rule": "HostPolicy", "allowed": False}}
                   for e in events)
    assert audit.read_bytes() == before
    policy.write_text(json.dumps(required))

    expected = app.run("get", address)
    with (app.home / "vault.json").open("rb") as inherited:
        fd = inherited.fileno()
        count = introductions()
        result = attempt(f"probe:{fd}:{app.home}", pass_fds=[fd])
        assert result.returncode == 0 and result.stdout == expected and not result.stderr, result
        assert inherited.tell() == 0 and introductions() == count + 2
    count = introductions()
    result = attempt("other:" + saturday.split("/")[1])
    assert result.returncode == 1 and not result.stdout and b"read reference refused" in result.stderr, result
    assert introductions() == count + 2
    out, events = capture(app, "get", address, "--confined", status=1,
                          TN_TEST_GET="other:" + saturday.split("/")[1])
    assert not out and not sent(events, "Read") and not sent(events, "Output")
    assert any(e["operation"] == "Read" and e["detail"] == {"Permission": {"rule": "HostPolicy", "allowed": False}}
               for e in events)
    assert outcome(events, "Cleanup", "Stopped")
    assert app.tn("get", saturday, "--confined")["value"] == "Bring the spare key"

    master, slave = os.openpty()
    try:
        result = attempt(stdout=slave)
        assert result.returncode == 0 and not result.stderr
        assert select.select([master], [], [], 2)[0]
        assert os.read(master, 4096).replace(b"\r\n", b"\n") == expected
    finally:
        os.close(master)
        os.close(slave)
    with subprocess.Popen(args, env=app.env, stdout=subprocess.PIPE, stderr=subprocess.PIPE) as producer:
        piped = subprocess.check_output(["cat"], stdin=producer.stdout, timeout=8)
        assert producer.wait(timeout=3) == 0 and piped == expected and not producer.stderr.read()
    reader, writer = os.pipe()
    os.close(reader)
    try:
        result = attempt(stdout=writer)
        assert result.returncode == 1 and b"writing confined result" in result.stderr, result
        _, events = capture(app, "get", address, "--confined", stdout=writer, status=1)
        assert outcome(events, "Read", "Acknowledged") and outcome(events, "Output", "LocalFailure")
        assert outcome(events, "Cleanup", "Stopped")
    finally:
        os.close(writer)

    for fault, kill_parent in [("wait", False), ("wait", True), ("timeout", False)]:
        count = introductions()
        with subprocess.Popen(args, env=dict(app.env, TN_TEST_GET=fault),
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE) as parent:
            try:
                link = Path(f"/proc/{parent.pid}/task/{parent.pid}/children")
                child, = until(lambda: link.read_text().split())
                child = int(child)
                until(lambda: int(status(child)["Seccomp_filters"]) == int(status(parent.pid)["Seccomp_filters"]) + 1)
                assert int(status(child)["NoNewPrivs"]) == 1 and os.getsid(child) == child
                if fault == "wait":
                    os.kill(parent.pid if kill_parent else child, signal.SIGKILL)
                out, err = parent.communicate(timeout=5)
                assert parent.returncode and not out and introductions() == count + 2, (out, err)
                if fault == "timeout":
                    assert b"timed out" in err, err
                until(lambda: not Path(f"/proc/{child}").exists())
            finally:
                if parent.poll() is None:
                    parent.kill()
    print("tn worker refused local access and a second item. Terminal, pipeline, closed pipe, "
          "parent loss, worker loss and timeout passed.", flush=True)

    # Alternate modes on the same revision. Include process startup and agent approvals.
    timings = {"ordinary": [], "--limited": [], "--confined": []}
    reference = app.run("-o", "json", "get", address)
    for _ in range(5):
        for mode, samples in timings.items():
            start = time.monotonic_ns()
            result = app.run("-o", "json", "get", address, *([] if mode == "ordinary" else [mode]))
            samples.append((time.monotonic_ns() - start) / 1e6)
            assert result == reference
    print("tn get median ms", {k: round(median(v), 2) for k, v in timings.items()}, flush=True)
    observed_commands(app, address, reference, introductions)


require_offline()
startup()
with tempfile.TemporaryDirectory() as tmp:
    app = install(Path(tmp), BIN, "home")
    with app.operator(40), app.agent(140):
        trial(app)
