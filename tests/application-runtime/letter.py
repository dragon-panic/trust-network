"""One revision, two submissions, two private histories."""
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
from hashlib import sha256
import json
import os
import select
import shutil
import subprocess
from uuid import UUID

from desktop_lab import BIN
from participants import install


def check_redacted(raw, digest):
    assert digest.encode() not in raw
    assert json.dumps(list(bytes.fromhex(digest)), separators=(",", ":")).encode() not in raw


def receive(pipe, size):
    data = bytearray()
    while len(data) < size:
        assert select.select([pipe], [], [], 10)[0], "IDS reply timeout"
        chunk = pipe.read(size - len(data))
        assert chunk, "incomplete IDS reply"
        data.extend(chunk)
    return bytes(data)


def packet(pipe):
    header = receive(pipe, 4)
    size = int.from_bytes(header, "big")
    assert 0 < size <= 1024 * 1024
    return header + receive(pipe, size)


@contextmanager
def lose_save_reply(app):
    """Pass through Resources' list, then discard the edit's final encrypted frame."""
    data = app.home / "operator/data"
    queue = data / "listen"
    live = queue.rename(data / "provider")
    os.mkfifo(queue, 0o600)

    def relay(incoming):
        with live.open("wb", buffering=0) as provider:
            provider.write(receive(incoming, 36))
            edit = receive(incoming, 36)
            reply = data / f"{UUID(edit.decode())}.out"
            # Only the return stream is relayed. Requests go directly to the IDS.
            with reply.open("wb") as client:
                reply.unlink()
                os.mkfifo(reply, 0o600)
                with open(os.open(reply, os.O_RDWR), "rb", buffering=0) as source:
                    provider.write(edit)
                    client.write(receive(source, 1))  # FIFO rendezvous
                    client.flush()
                    for _ in range(3):  # welcome, restricted opening, current record
                        client.write(packet(source))
                        client.flush()
                    packet(source)  # submit reply

    try:
        with open(os.open(queue, os.O_RDWR), "rb", buffering=0) as incoming, ThreadPoolExecutor(1) as pool:
            loss = pool.submit(relay, incoming)
            yield
            loss.result()
    finally:
        live.replace(queue)


def capture(app, report, *args, refused=False):
    path = app.root / report
    path.touch(mode=0o600, exist_ok=False)
    with path.open("wb") as history:
        result = subprocess.run([BIN / "tn", "-o", "json", *args, "--activity"],
                                cwd=app.root, env=app.env, stdout=subprocess.PIPE,
                                stderr=history, timeout=20)
    assert result.returncode == int(refused), (report, result.returncode)
    if refused:
        assert not result.stdout
    else:
        return json.loads(result.stdout)


def retry(app, address, proposal):
    # Establish what was already durable before authorizing a separate CLI retry.
    committed = app.tn("get", "--limited", address)
    assert committed["revision"] == 2 and committed["digest"] == proposal["digest"]
    draft = app.root / "letter.txt"
    draft.write_text("Meet by the gate")
    retried = capture(app, "retry", "put", "--limited", address, draft,
                      "--schema", "personal/note/1", "--expected", "1")
    assert retried["revision"] == 2 and retried["digest"] == proposal["digest"]


def share(app, address, record):
    jo = install(app.root, BIN, "independent")
    shutil.copy(app.home / "networks/home", jo.home / "networks/home")
    with jo.agent(30):
        jo.tn("persona", "create", "jo")
        reader = jo.tn("network", "enroll", "jo", "--network", "home")["subject"]
        jo.tn("persona", "use", "jo", "--network", "home")
        network = app.tn("whoami")["network"]
        for service in (network, record["accepted_by"]):
            app.tn("network", "permit", "home", reader, service)
        app.tn("access", "lookup", "notes", reader, "--allow")
        grant = ["access", "grant", address, reader, "--through", "2100000000"]
        terms = app.tn(*grant, "--preview")
        assert terms["item"] == record["key"] and terms["reader"] == reader
        assert terms["operation"] == "Read" and terms["provider"] == record["accepted_by"]
        reference = capture(app, "grant", *grant, "--review", terms["review"])["grant"]
        # Same item, same provider, same expiry. The most recent grant
        # belongs to a different reader and has no withdrawal receipt.
        lee = install(app.root, BIN, "other-reader")
        shutil.copy(app.home / "networks/home", lee.home / "networks/home")
        with lee.agent(10):
            lee.tn("persona", "create", "lee")
            other = lee.tn("network", "enroll", "lee", "--network", "home")["subject"]
        second = capture(app, "second-grant", "access", "grant", address, other,
                         "--through", "2100000000")["grant"]
        assert reference != second
        target = "/".join(record[name] for name in ("owner", "collection", "key"))
        saved = capture(jo, "read", "get", target, "--export", "letter.txt")
        assert saved["digest"] == record["digest"]
        capture(jo, "existing", "get", target, "--export", "letter.txt", refused=True)
        assert capture(app, "withdraw", "access", "withdraw", reference)["withdrawn"] == reference
        grants = {row["grant"]: row for row in app.tn("access", "list")}
        assert set(grants) == {reference, second}
        assert not grants[second]["withdrawn"] and grants[second]["reader"] == other
        receipt = grants[reference]
        assert receipt["withdrawn"] and receipt["grant"] == reference
        assert receipt["reader"] == reader and receipt["item"] == record["key"]
        assert receipt["earlier_copies"] == "unknown"
        capture(jo, "refused", "get", target, "--export", "another.txt", refused=True)
        assert not (jo.root / "another.txt").exists()
        for report, handle in (("grant", reference), ("second-grant", second), ("withdraw", reference)):
            raw = (app.root / report).read_bytes()
            check_redacted(raw, handle)
            details = [e["detail"] for e in json.loads(raw)["events"] if isinstance(e["detail"], dict)]
            kind = "GrantWithdrawn" if report == "withdraw" else "ItemReadGrant"
            decision, = [detail[kind] for detail in details if kind in detail]
            assert bytes(decision["link"]) == sha256(f"activity/grant/1/{handle}".encode()).digest()
            assert bytes(decision["link"]).hex() != handle
    return jo, reader, network


def review(app, initial, recovery, jo, reader, network, record):
    def history(site, subject, *reports):
        args = ["review", network, subject, *reports, "--trace"]
        cli = json.loads(site.run(*args))
        desktop = subprocess.check_output([BIN / "tn-app", *args], cwd=site.root,
                                          env=site.env, timeout=10)
        assert cli == json.loads(desktop)
        assert record["value"].encode() not in desktop
        check_redacted(desktop, record["key"])
        coverage = cli["coverage"]
        assert not coverage["gaps"] and not coverage["truncated"] and not coverage["unavailable_reports"]
        return cli

    def rows(events, operation, detail):
        return [e for e in events if e["operation"] == operation and e["detail"] == detail]

    ids = {"Ids": list(UUID(record["accepted_by"]).bytes)}
    revision = {"revision": 2, "digest": list(bytes.fromhex(record["digest"]))}
    original = history(app, record["owner"], initial)
    assert not original["accepted"] and any(e["operation"] == "Submit" for e in original["unresolved"])
    allowed, = rows(original["events"], "ReviseText", {"Permission": {"rule": "Once", "allowed": True}})
    admitted, = rows(original["events"], "ReviseText", {"Authority": "Admitted"})
    signed, = rows(original["events"], "SignRecord", {"Outcome": "Acknowledged"})
    lost, = rows(original["events"], "Submit", {"Outcome": "Unknown"})
    assert lost["guest"] == "Notes" and lost["release"] and lost["release"] == admitted["release"]
    assert lost["action"] == signed["action"] == allowed["action"]
    assert signed["recipient"] == "Agent" and lost["recipient"] == ids
    assert "Item" in lost["scope"] and signed["scope"] == lost["scope"]

    owner = history(app, record["owner"], initial, "retry", recovery, "grant", "second-grant", "withdraw")
    events = owner["events"]
    assert owner["totals"]["accepted"] == 1 and not owner["unresolved"]
    attempts = rows(events, "Submit", {"Proposed": revision})
    assert len(attempts) == 2 and {e["source"] for e in attempts} == {"Desktop", "Cli"}
    accepted, = rows(events, "Submit", {"Accepted": revision})
    recovered, = rows(events, "Read", {"Inspected": revision})
    assert accepted["source"] == "Cli" and recovered["source"] == "Desktop"
    grants = rows(events, "Grant", {"Outcome": "Acknowledged"})
    assert len(grants) == 2
    decisions = [e["detail"]["ItemReadGrant"] for e in events if "ItemReadGrant" in e["detail"]]
    assert len(decisions) == 2 and all(d["through"] == 2100000000 for d in decisions)
    removal, = [e["detail"]["GrantWithdrawn"] for e in events if "GrantWithdrawn" in e["detail"]]
    linked, = [d for d in decisions if d["link"] == removal["link"]]
    assert linked["reader"] == list(UUID(reader).bytes)
    assert not any(e["operation"] == "Export" for e in events)
    withdrawn, = rows(events, "Revoke", {"Outcome": "Acknowledged"})
    assert all(e["recipient"] == ids and e["scope"] == lost["scope"]
               for e in [*attempts, accepted, recovered, *grants])
    assert withdrawn["recipient"] == ids
    assert withdrawn["scope"] == {"Collection": list(UUID(record["collection"]).bytes)}
    assert all(e["subject"] == list(UUID(record["owner"]).bytes) for e in events)
    print("Notes lost the IDS reply. The CLI retry and desktop inspection agree on revision 2. "
          "Mira can match the withdrawal to Jo alone. Delivery to Jo is unknown here.", flush=True)

    received = history(jo, reader, "read", "refused")["events"]
    assert all(e["subject"] == list(UUID(reader).bytes) and e["source"] == "Cli" for e in received)
    read, = rows(received, "Read", {"Inspected": revision})
    refused, = rows(received, "Read", {"Outcome": "Refused"})
    assert read["recipient"] == refused["recipient"] == ids
    assert read["scope"] == refused["scope"] == lost["scope"]
    output, = rows(received, "Output", {"Outcome": "Acknowledged"})
    exported, = rows(received, "Export", {"Exported": revision})
    assert exported["recipient"] == "Local" and exported["scope"] == read["scope"]
    assert read["session"] == output["session"] == exported["session"] != refused["session"]
    failure = history(jo, reader, "existing")["events"]
    assert rows(failure, "Read", {"Inspected": revision})
    assert rows(failure, "Export", {"Outcome": "LocalFailure"})
    assert not rows(failure, "Export", {"Exported": revision})
    assert "letter.txt" not in json.dumps(received + failure)
    assert (jo.root / "letter.txt").read_text() == record["value"]
    print("Jo's CLI verified revision 2. The IDS refused a fresh read. The earlier file still "
          "matches. Whether Jo read or shared it remains unknown.", flush=True)
