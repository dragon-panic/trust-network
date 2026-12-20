"""Two independent installations inside tn-net-test. Nothing runs on the host."""
from contextlib import contextmanager
from hashlib import sha256
import json
import os
from pathlib import Path
import secrets
import select
import socket
import subprocess
import sys
import tempfile

via = Path("/work/live-relay").exists()
home = Path("/tmp/client")
os.umask(0o077)
os.environ["TN_HOME"] = str(home)
password = secrets.token_hex(24).encode() + b"\n"


def send(value):
    print(json.dumps(value, separators=(",", ":")), flush=True)


def receive():
    return json.loads(input())


def write(path, value):
    Path(path).write_text(json.dumps(value))


def tn(*args, data=b"", denied=False):
    result = subprocess.run(["/work/tn", "-o", "json", *args], input=data,
                            capture_output=True, timeout=20)
    if denied:
        assert result.returncode != 0 and not result.stdout, args[:2]
        return result.stderr.decode()
    if result.returncode:
        raise RuntimeError(f"{args[:2]} failed {result.stderr.decode()[-320:]}")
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
        except Exception:
            log.seek(0)
            print(log.read().decode()[-300:], file=sys.stderr)
            raise
        finally:
            if child.poll() is None:
                child.kill()
                child.wait()


def agent(count, reader=False):
    command = ["/work/tn-agent", "serve"]
    if reader:
        command += ["--policy", "agent.json"]
    return console(command, password + b"yes\n" * count, ["agent", "lock"])


def operator(count):
    return console(["/work/tn", "start", "--link-policy", "link.json"],
                   b"yes\n" * count, ["stop"])


def evidence(address):
    proof = tn("describe", "item", address)["evidence"]
    shared = [proof["record"], proof["receipt"]]
    return sha256(json.dumps(shared, sort_keys=True).encode()).hexdigest()


def sync(stage):
    send(stage)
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


def host():
    public = receive()
    address = "10.77.2.2" if via else "10.77.3.2"
    policy = {"device": "line0" if via else "alt0",
              "bind": {"directory": address + ":44443", "storage": address + ":44444"},
              "peer": public.pop("exit") if via else public}
    tn("init", "--network", "home", "--routed", "--console-stdin", data=password * 2)

    def contacts():
        write("link.json", policy)
        return json.loads(subprocess.check_output(
            ["/work/tn-node", "--home", str(home / "operator"), "contacts",
             "--link-policy", "link.json"], stdin=subprocess.DEVNULL, timeout=10))

    if via:
        send(contacts())
        policy["relay"] = public
    write("contact.json", contacts())
    with operator(11), agent(6):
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
        invite = tn("network", "invite", "home", "--contact", "contact.json",
                    "--once", "--out", "invite.json")
        raw = Path("invite.json").read_text()
        assert all(secret not in raw for secret in ("/tmp", "alt0", "private_key", "local-fifo"))
        send({"invitation": json.loads(raw), "fingerprint": invite["fingerprint"],
              "friday": tn("address", friday), "monday": tn("address", monday), "digest": digest})
        jo = receive()["reader"]
        sync("enrolled")
        grant = tn("access", "grant", friday, jo, "--through", "2100000000")
        tn("access", "lookup", "notes", jo, "--allow")
        tn("network", "permit", "home", jo, invite["network"])
        sync("directory")
        tn("network", "permit", "home", jo, invite["network"], "--deny")
        tn("network", "permit", "home", jo, storage)
        sync("storage")
        tn("network", "permit", "home", jo, invite["network"])
        tn("access", "lookup", "notes", jo, "--deny")
        sync("lookup")
        tn("access", "lookup", "notes", jo, "--allow")
        sync("granted")
        tn("access", "withdraw", grant["grant"])
        assert tn("access", "list")[0]["withdrawn"]
        sync("withdrawn")
    with operator(0), agent(0):
        assert evidence(friday) == digest
        assert tn("access", "list")[0]["withdrawn"]
        sync("restart")


def laptop():
    assert not home.exists()
    address = "10.77.1.1" if via else "10.77.3.1"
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
    # A local port conflict allows the attachment challenge to finish while
    # blocking onward carriage to the IDS. Release the port without rejoining.
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as busy:
        busy.bind((address, 44444))
        joined = tn(*join, public["fingerprint"])
        assert joined["delivery"] == "pending" and not joined["enrolled"]
    attachment = (home / "networks/home").read_bytes()
    assert not (home / "operator").exists() and not (home / "vault.json").exists()
    tn("get", friday, denied=True)
    subprocess.run(["/work/tn-agent", "init", "--console-stdin"], input=password * 2,
                   stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, check=True, timeout=15)

    def application(binary, operations):
        return {"name": binary, "program": "/work/" + binary, "manager": True,
                "allow": [{"operation": op} for op in operations.split()]}

    write("agent.json", {"applications": [
        application("tn", "list create lock connect register"),
        application("note-reader", "list connect register"),
    ]})
    with agent(8, reader=True):
        for name in ("jo", "lee"):
            tn("persona", "create", name)
        race = json.loads(subprocess.check_output(
            ["/work/note-reader", "race", preview["offer"]], timeout=20, stdin=subprocess.DEVNULL))
        winner = race["winner"]
        enroll = ("network", "enroll", winner, "--network", "home", "--offer", preview["offer"])
        enrollment = tn(*enroll)
        assert enrollment["receipt"] == race["receipt"]
        tn("persona", "use", winner, "--network", "home")
        send({"reader": enrollment["subject"]})
        for stage in ("enrolled", "directory", "storage", "lookup"):
            assert receive() == stage
            reason = tn("get", friday, denied=True)
            expected = "private assignment" if stage == "lookup" else "circuit permission denied"
            assert expected in reason, reason
            send(stage)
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
        Path("friday").write_text(friday)
        with subprocess.Popen(["/work/note-reader", winner], stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE) as reader:
            assert reader.stdout.readline() == b"verified\n"
            send("granted")
            assert receive() == "withdrawn"
            assert reader.communicate(b"withdrawn\n", timeout=10)[0] == b"refused\n"
            assert reader.returncode == 0
        assert "resource permission denied" in tn("get", friday, denied=True)
        send("withdrawn")
    assert receive() == "restart"
    with agent(2, reader=True):
        assert tn(*enroll)["receipt"] == enrollment["receipt"]
        assert (home / "networks/home").read_bytes() == attachment
        assert "resource permission denied" in tn("get", friday, denied=True)
        assert "resource permission denied" in tn("get", monday, denied=True)
    send("restart")


if __name__ == "__main__":
    assert Path.cwd() == Path("/tmp") and Path(__file__) == Path("/work/note.py")
    {"laptop": laptop, "host": host}[sys.argv[1]]()
