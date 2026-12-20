"""Owner and reader roles for the private FIFO, direct QUIC and relay trials."""
from contextlib import contextmanager
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import secrets
import select
import socket
import subprocess
import sys
import tempfile


def artifacts(directory):
    def digest(path):
        with path.open("rb") as stream:
            return file_digest(stream, "sha256").hexdigest()

    manifest = directory / "manifest.json"
    names = ("tn", "tn-agent", "tn-node", "note-reader")
    for path in [manifest, *(directory / name for name in names)]:
        if not path.is_mount() or not os.statvfs(path).f_flag & os.ST_RDONLY:
            raise RuntimeError(f"expected read-only mount for {path.name}")
    files = json.loads(manifest.read_bytes())
    actual = {name: digest(directory / name) for name in names}
    if any(files.get(name) != value for name, value in actual.items()):
        raise RuntimeError("mixed acceptance programs")
    return dict(actual, manifest=digest(manifest), script=digest(Path(__file__)))


def program(name):
    return str(reader_path if name == "note-reader" else programs / name)


def report(stage, **checks):
    send({"stage": stage, "checks": list(checks.items())})


def send(value):
    print(json.dumps(value, separators=(",", ":")), flush=True)


def receive():
    return json.loads(input())


def write(path, value):
    Path(path).write_text(json.dumps(value))


def tn(*args, data=b"", denied=False):
    result = subprocess.run([program("tn"), "-o", "json", *args], input=data,
                            capture_output=True, timeout=20)
    if denied:
        assert result.returncode != 0 and not result.stdout, args[:2]
        return result.stderr.decode()
    if result.returncode:
        raise RuntimeError(f"tn {args[0]} failed ({result.returncode})")
    return json.loads(result.stdout)


@contextmanager
def console(command, answers, stop):
    with tempfile.TemporaryFile() as log, subprocess.Popen(
            [*command, "--console-stdin"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            stderr=log) as child:
        try:
            child.stdin.write(answers)
            child.stdin.close()
            assert select.select([child.stdout], [], [], 15)[0]
            assert b"ready" in child.stdout.readline(), "startup failed"
            yield
            tn(*stop)
            assert child.wait(timeout=10) == 0
        finally:
            if child.poll() is None:
                child.kill()
                child.wait()


def agent(count, reader=False):
    command = [program("tn-agent"), "serve"]
    if reader:
        command += ["--policy", "agent.json"]
    return console(command, password + b"yes\n" * count, ["agent", "lock"])


def operator(count):
    return console([program("tn"), "start", *([] if fifo else ["--link-policy", "link.json"])],
                   b"yes\n" * count, ["stop"])


def evidence(address):
    proof = tn("describe", "item", address)["evidence"]
    shared = [proof["record"], proof["receipt"]]
    return sha256(json.dumps(shared, sort_keys=True).encode()).hexdigest()


def sync(stage, **checks):
    report(stage, **checks)
    command = receive()
    while stage == "granted" and command != stage:
        if command == "agent host":
            send(tn("agent", "status")["status"])
        elif command == "operator status":
            send("online" if tn("status")["storage"] else "unavailable")
        elif command == "operator grants":
            send(len([r for r in tn("access", "list") if not r["withdrawn"]]))
        else:
            raise ValueError("unknown operator command")
        command = receive()
    assert command == stage


def network_host():
    public = receive()
    address = "10.77.2.2" if via else "10.77.3.2"
    policy = {"device": "line0" if via else "alt0",
              "bind": {"directory": address + ":44443", "storage": address + ":44444"},
              "peer": public.pop("exit") if via else public}
    tn("init", "--network", "home", "--routed", "--console-stdin", data=password * 2)

    def contacts():
        write("link.json", policy)
        return json.loads(subprocess.check_output(
            [program("tn-node"), "--home", str(home / "operator"), "contacts",
             "--link-policy", "link.json"], stdin=subprocess.DEVNULL, timeout=10))

    if via:
        send(contacts())
        policy["relay"] = public
    write("contact.json", contacts())


def host():
    if fifo:
        tn("init", "--network", "home", "--console-stdin", data=password * 2)
    else:
        network_host()
    with operator(16), agent(10):
        storage = tn("status")["storage"]
        tn("persona", "create", "mira")
        tn("network", "enroll", "mira", "--network", "home")
        tn("persona", "use", "mira", "--network", "home")
        tn("collection", "create", "notes", "--schema", "personal/note/1")
        assert not tn("collections")["incomplete"]
        friday, monday = ["notes/" + sha256(day).hexdigest() for day in (b"Friday", b"Monday")]
        for address, note in ((friday, "Meet at the orchard"), (monday, "Private")):
            Path("note").write_text(note)
            tn("put", address, "note", "--schema", "personal/note/1", "--expected", "0")
        digest = evidence(friday)
        sample = "notes/" + sha256(b"sample").hexdigest()
        payload = b"".join(sha256(i.to_bytes(4)).digest() for i in range(4160))
        Path("sample").write_bytes(payload)
        tn("put", sample, "sample", "--stream", "--schema", "personal/note/1", "--expected", "0")
        contact = [] if fifo else ["--contact", "contact.json"]
        invite = tn("network", "invite", "home", *contact, "--once", "--out", "invite.json")
        raw = Path("invite.json").read_text()
        if not fifo:
            assert all(secret not in raw for secret in ("/tmp", "alt0", "private_key", "local-fifo"))
        send({"invitation": json.loads(raw), "fingerprint": invite["fingerprint"],
              "friday": tn("address", friday, "--pin"), "monday": tn("address", monday),
              "digest": digest, "sample": tn("address", sample, "--pin"),
              "range_digest": sha256(payload[131000:131200]).hexdigest()})
        jo = receive()["reader"]
        grant = tn("access", "grant", friday, jo, "--through", "2100000000")
        assert grant["reader"] == jo and not tn("access", "list")[0]["withdrawn"]
        sync("enrolled", grant="active", circuits="neither")
        tn("access", "lookup", "notes", jo, "--allow")
        tn("network", "permit", "home", jo, invite["network"])
        sync("directory", circuits="directory", lookup="allowed")
        tn("network", "permit", "home", jo, invite["network"], "--deny")
        tn("network", "permit", "home", jo, storage)
        sync("storage", circuits="storage")
        tn("network", "permit", "home", jo, invite["network"])
        tn("access", "lookup", "notes", jo, "--deny")
        sync("lookup", circuits="both", lookup="private")
        tn("access", "lookup", "notes", jo, "--allow")
        sync("granted", lookup="allowed")
        if not omit:
            confirmation = tn("access", "withdraw", grant["grant"])
            assert confirmation["withdrawn"] == grant["grant"] and confirmation["receipt"]
        current, = tn("access", "list")
        assert current["withdrawn"] == (not omit) and not current["withdrawal_pending"]
        assert tn("get", friday)["value"] == "Meet at the orchard"
        sync("withdrawn", withdraw="confirmed" if current["withdrawn"] else "active", owner="verified")
    with operator(0), agent(2):
        assert evidence(friday) == digest
        assert tn("access", "list")[0]["withdrawn"] == (not omit)
        tn("access", "grant", sample, jo, "--through", "2100000000")
        sync("restart", restart="verified", grant="active")


def laptop():
    assert not home.exists()
    address = "10.77.1.1" if via else "10.77.3.1"
    if not fifo:
        setup = ("network", "prepare", "home", "--device", "roof0" if via else "alt0",
                 "--directory", address + ":44443", "--storage", address + ":44444")
        peer = tn(*setup)
        assert tn(*setup) == peer
        send(peer)
    public = receive()
    friday, monday = public["friday"], public["monday"]
    write("invitation", public["invitation"])
    preview = tn("network", "join", "invitation", "--inspect")
    assert preview["fingerprint"] == public["fingerprint"]
    join = ("network", "join", "invitation", "--name", "home", "--fingerprint")
    assert "fingerprint mismatch" in tn(*join, "0" * 64, denied=True)
    assert not (home / "networks/home").exists()
    if via:
        # The first relay connection answers with a different service
        # certificate. No attachment is installed before the pinned reply.
        tn(*join, public["fingerprint"], denied=True)
        assert not (home / "networks/home").exists()
    if fifo:
        tn(*join, public["fingerprint"])
    else:
        # Block onward carriage without preventing the attachment challenge.
        with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as busy:
            busy.bind((address, 44444))
            joined = tn(*join, public["fingerprint"])
            assert joined["delivery"] == "pending" and not joined["enrolled"]
    attachment = (home / "networks/home").read_bytes()
    assert not (home / "operator").exists() and not (home / "vault.json").exists()
    tn("get", friday, denied=True)
    subprocess.run([program("tn-agent"), "init", "--console-stdin"], input=password * 2,
                   stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, check=True, timeout=15)

    def application(binary, operations):
        return {"name": binary, "program": program(binary), "manager": True,
                "allow": [{"operation": op} for op in operations.split()]}

    write("agent.json", {"applications": [
        application("tn", "list create lock connect register"),
        application("note-reader", "list connect register"),
    ]})
    with agent(8, reader=True):
        for name in ("jo", "lee"):
            tn("persona", "create", name)
        race = json.loads(subprocess.check_output(
            [program("note-reader"), "race", preview["offer"]], timeout=20, stdin=subprocess.DEVNULL))
        winner = race["winner"]
        enroll = ("network", "enroll", winner, "--network", "home", "--offer", preview["offer"])
        enrollment = tn(*enroll)
        assert enrollment["receipt"] == race["receipt"] and enrollment["subject"] == race["subject"]
        tn("persona", "use", winner, "--network", "home")
        send({"reader": enrollment["subject"]})
        Path("friday").write_text(friday)
        for stage, missing in (("enrolled", "directory"), ("directory", "storage"),
                               ("storage", "directory"), ("lookup", "private")):
            assert receive() == stage
            subprocess.run([program("note-reader"), winner, stage], check=True,
                           stdin=subprocess.DEVNULL, timeout=20)
            reason = tn("get", friday, denied=True)
            expected = "private assignment" if stage == "lookup" else "circuit permission denied"
            assert expected in reason, "missing explicit refusal"
            checks = {"offer": "verified", "resolve": "verified"} if stage == "enrolled" else {}
            report(stage, **checks, read=missing)
        command = receive()
        while command != "granted":
            if command == "agent laptop":
                send(tn("agent", "status")["status"])
            elif command in ("reader friday", "reader monday"):
                try:
                    if command == "reader friday":
                        send(tn("get", friday)["value"])
                    else:
                        reason = tn("get", monday, denied=True)
                        send("private" if "resource permission denied" in reason else "unavailable")
                except (RuntimeError, subprocess.TimeoutExpired):
                    send("unavailable")
            else:
                raise ValueError("unknown reader command")
            command = receive()
        assert tn("get", friday)["value"] == "Meet at the orchard"
        assert evidence(friday) == public["digest"]
        assert "resource permission denied" in tn("get", monday, denied=True)
        with subprocess.Popen([program("note-reader"), winner, "granted"], stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE) as reader:
            try:
                assert select.select([reader.stdout], [], [], 20)[0], "reader timeout"
                result = json.loads(reader.stdout.readline(512))
                assert result["direct"] != fifo
                if fifo:
                    # The live circuit owns two unlinked FIFOs in the private IDS directory.
                    paths = [str(fd.readlink()) for fd in Path(f"/proc/{reader.pid}/fd").iterdir()
                             if fd.is_fifo()]
                    for suffix in (".in (deleted)", ".out (deleted)"):
                        assert any("/operator/data/" in path and path.endswith(suffix) for path in paths)
                boundary = {} if fifo else dict(callback="refused", write="refused", administration="refused")
                report("granted", read="verified", revision=result["revision"], signature="verified",
                       receipt="verified", content="verified", monday="item", listing="refused", **boundary)
                assert receive() == "withdrawn"
                live = reader.communicate(b"withdrawn\n", timeout=10)[0].decode().strip()
                assert reader.returncode == 0 and live in ("item", "allowed")
            finally:
                if reader.poll() is None:
                    reader.kill()
        report("withdrawn", live=live, fresh=retry(friday))
    assert receive() == "restart"
    with agent(2, reader=True):
        assert tn(*enroll)["receipt"] == enrollment["receipt"]
        assert (home / "networks/home").read_bytes() == attachment
        fresh = retry(friday)
        assert "resource permission denied" in tn("get", monday, denied=True)
        for key in ("sample", "range_digest"):
            Path(key).write_text(public[key])
        subprocess.run([program("note-reader"), winner, "range"], check=True,
                       stdin=subprocess.DEVNULL, timeout=30)
    report("restart", enrollment="recovered", attachment="verified", fresh=fresh, monday="item",
           range="verified")


def retry(friday):
    if omit:
        assert tn("get", friday)["value"] == "Meet at the orchard"
        return "allowed"
    assert "resource permission denied" in tn("get", friday, denied=True)
    return "item"


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("guest assertions required")
    fifo = len(sys.argv) > 2
    via = not fifo and Path("/work/live-relay").exists()
    omit = fifo and sys.argv[4] == "omit"
    programs = Path(sys.argv[2]) if fifo else Path("/work")
    reader_path = Path(sys.argv[3]) if fifo else programs / "note-reader"
    if not fifo:
        assert Path.cwd() == Path("/tmp") and Path(__file__) == Path("/work/note.py")
        if not via:
            send(artifacts(programs))
    home = Path.cwd() / "client"
    os.umask(0o077)
    os.environ["HOME"] = str(Path.cwd())
    os.environ.pop("TN_AGENT_SOCKET", None)
    os.environ["TN_HOME"] = str(home)
    password = secrets.token_hex(24).encode() + b"\n"
    {"laptop": laptop, "host": host}[sys.argv[1]]()
