"""Exercise the publisher guide with a dedicated application wallet and two Archives."""
from contextlib import contextmanager
from hashlib import sha256
import json
from pathlib import Path
import select
import subprocess
import tempfile
import time
from uuid import UUID

from desktop_lab import BIN, PACKAGES, ROOT, Installation, require_offline


@contextmanager
def independent_archive(operator, attachment):
    command = ["tn-node", "--home", operator.root / "dedicated", "archive",
               "--network", attachment, "--capacity", "1073741824"]
    with subprocess.Popen(command, cwd=operator.root, env=operator.env, stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE) as process:
        try:
            assert select.select([process.stdout], [], [], 20)[0], "Archive startup timeout"
            ready = json.loads(process.stdout.readline())
            assert ready["status"] == "ready" and ready["profile"] == "content-archive/3"
            yield ready
            process.stdin.close()
            assert process.wait(timeout=15) == 0
        finally:
            if process.poll() is None:
                process.kill()
                process.wait()


def exercise(operator, network, archive):
    home = operator.root / "publisher"
    attachment = operator.home / "networks/home"

    def command(*args, refused=None):
        result = subprocess.run(["tn-app", *args], cwd=operator.root, env=operator.env,
                                capture_output=True, text=True, timeout=45)
        if refused:
            assert result.returncode and refused in result.stderr, (args, result.stderr)
            return
        assert result.returncode == 0, (args, result.stderr)
        return json.loads(result.stdout)

    def publisher(action, *args, **kwargs):
        return command("publisher", action, home, *args, **kwargs)

    identity = publisher("init", attachment)
    issuer = network["issuer"]
    assert identity["network"] == str(UUID(bytes=bytes(issuer["id"])))
    assert identity["network_key_sha256"] == sha256(bytes(issuer["key"])).hexdigest()
    subject = identity["subject"]
    assert publisher("enroll")["enrolled"] == subject
    placement = publisher("assign")
    assert placement == publisher("placement") and not placement["disclosed"]
    publisher("setup", "0" * 64, refused="review application placement again")
    assert publisher("setup", placement["approval"]) == {**placement, "disclosed": True}

    bundle = home / "notes-1.tnapp"
    signed = publisher("sign", ROOT / "applications/notes/declaration.json",
                       PACKAGES / "notes.wasm", "1", bundle)
    report = command("releases", "inspect", bundle)
    digest = sha256(bundle.read_bytes()).hexdigest()
    assert report["sha256"] == signed["sha256"] == digest
    declaration = report["declaration"]
    assert declaration["network"] == issuer["id"] and declaration["sequence"] == 1
    assert declaration["subject"] == list(UUID(subject).bytes)
    assert sha256(bytes(declaration["publisher"])).hexdigest() == identity["key_sha256"]

    through = str(int(time.time()) + 86400)
    options = (archive, through, "--latest-after", "0", "--feed-after", "0")
    publisher("publish", bundle, "0" * 64, *options, refused="different application bundle")
    release = publisher("publish", bundle, digest, *options)
    prefix = f'ids://{identity["network"]}/{subject}/{identity["collection"]}/'
    pin = release["published"]["release"]
    exact = prefix + sha256(f"release/{digest}".encode()).hexdigest()
    assert release["exact"] == exact + "?schema=tn/application-release/1&rev=1&digest=" + bytes(pin["digest"]).hex()
    assert release["latest"] == prefix + sha256(b"latest").hexdigest() + "?schema=tn/application-release/1"
    assert release["feed"] == prefix + sha256(b"feed").hexdigest() + "?schema=tn/publication/1"
    bundle.unlink()
    publisher("resume", digest, *options, "--encoding", "packbits", refused="different placement")
    assert publisher("resume", digest, *options) == release

    with independent_archive(operator, attachment) as dedicated:
        supplier = dedicated["guid"]
        assert supplier != archive
        assert operator.tn("network", "permit", "home", subject, supplier)["allowed"]
        terms = (digest, supplier, str(int(time.time()) + 86400))
        order = publisher("retain", *terms)
        assert order == publisher("retain", *terms)
        assert order["archive"] == dedicated["service"] and order["receipts"]
        for receipt in order["receipts"]:
            assert receipt["issuer"] == dedicated["service"]
            inventory = receipt["body"]["inventory"]
            assert inventory["customer"] == declaration["subject"]
            assert inventory["through"] == int(terms[-1]) and inventory["blocks"]
    assert publisher("resume", digest, *options) == release
    print("Notes published, resumed without its source file and retained at a second Archive.", flush=True)


def check_publisher():
    require_offline()
    with tempfile.TemporaryDirectory() as directory:
        operator = Installation(Path(directory), BIN)
        info = operator.tn("init", "--network", "home", "--console-stdin", data=operator.password * 2)
        with operator.operator(12, "--archive") as ready:
            exercise(operator, info["network"], json.loads(ready)["archive"])
