"""Two real IDS notice endpoints and a separate, simulated deletion exchange."""
import json
import os
from pathlib import Path
import select
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "interop"))
from wire import compact, digest, guid, identity, require, sign, verify


def picture_notices(author, jo, reader, picture):
    # Subscription rights cover the entire collection. Keep only this picture's
    # changes here. The notices reveal an opaque key and revision, never pixels.
    collection = author.tn("private", "create", "photolog")
    source = collection["subject"] + "/" + collection["collection"]
    event = author.root / "caption"
    put = ["private", "put", "photolog", event, "--schema", "photo/caption/1"]
    watch = ["tn", "-o", "json", "watch", source, "--limited"]
    event.write_bytes(compact([picture, "First caption"]))
    item = author.tn(*put)["item"]
    grant = author.tn("private", "grant", "photolog", reader, "--access", "subscribe",
                      "--through", "2100000000")
    assert grant["keys"] == 0 and grant["reader"] == reader
    print("Start Sending Updates · IDS accepted Jo's grant for collection notices only", flush=True)

    def revise(expected, caption):
        event.write_bytes(compact([picture, caption]))
        assert author.tn(*put, "--item", item, "--expected", str(expected))["revision"] == expected + 1

    def expect_notice(batch, revision):
        notice, = batch["notices"]
        assert notice["key"] == item and notice["revision"] == revision
        assert notice["owner"] == collection["subject"] and notice["collection"] == collection["collection"]
        assert picture not in json.dumps(batch) and "records" not in batch

    with subprocess.Popen(watch, cwd=jo.root, env=jo.env, stdout=subprocess.PIPE) as receiver:
        try:
            def message():
                assert select.select([receiver.stdout], [], [], 20)[0], "no update"
                return json.loads(receiver.stdout.readline())

            snapshot = message()
            assert snapshot["notice_only"] and not snapshot["records"]
            print("Start Receiving Updates · Jo polls the IDS. No read access or keys", flush=True)
            revise(1, "Second caption")
            first = message()
            expect_notice(first, 2)
        finally:
            receiver.terminate()
            receiver.wait(timeout=5)
    print("Stop Receiving Updates · watch exited here. No remote cancellation. Grant still active", flush=True)

    revise(2, "Third caption")
    # The fresh poll proves the local stop left the grant in force. Delay
    # consuming its result until the sender has a verified withdrawal receipt.
    resume = [*watch, "--cursor", first["cursor"], "--once"]
    with subprocess.Popen(resume, cwd=jo.root, env=jo.env, stdout=subprocess.PIPE) as pending:
        assert pending.wait(timeout=20) == 0
        withdrawn = author.tn("private", "withdraw", "photolog", grant["grant"])
        assert withdrawn["withdrawn"] == grant["grant"] and withdrawn["receipt"]["signature"]
        late = json.loads(pending.stdout.read())
        expect_notice(late, 3)
    revise(3, "Fourth caption")
    denied = subprocess.run([*watch, "--cursor", late["cursor"], "--once"], env=jo.env,
                            cwd=jo.root, capture_output=True, timeout=20)
    assert denied.returncode != 0 and not denied.stdout and denied.stderr
    assert jo.tn("whoami")["identity"] == reader
    print("Stop Sending Updates · IDS confirmed withdrawal. Earlier batch survived. Next poll refused."
          " No acknowledgment from Jo to the sender", flush=True)


def deletion_review(pinned, agreement, request, receipt=None, lost=False):
    """Read local evidence only. The disposable processor is the sole supported recipient."""
    if pinned is None:
        return {"available": False}
    terms = verify(agreement, "trial/terms/1", pinned, agreement["body"])["body"]
    view = {"available": True, "obligation": terms["obligation"], "other_copies": "unknown"}
    if request is None:
        return view
    require(request["terms"] == digest(compact(agreement)) and request["recipient"] == pinned
            and request["picture"] == terms["picture"], "different agreement")
    view["request"] = "sent"
    view["answer"] = "no reply, deletion unknown" if lost else "awaiting reply"
    if receipt is not None:
        body = verify(receipt, "trial/response/1", pinned, receipt["body"])["body"]
        require(body["request"] == digest(compact(request)), "different deletion request")
        view["answer"] = "recipient statement"
        view["statement"] = body["statement"]
    return view


def deletion_fixture(author, jo, picture, download):
    # A disposable processor signs its own agreement and report. The real
    # publication service has no operation for asking Jo to delete anything.
    assert deletion_review(None, None, None) == {"available": False}
    processor = dict(id=guid(), seed=list(os.urandom(32)))
    pinned = identity(processor)
    terms = {"picture": picture, "obligation": "Delete the working copy within one day"}
    agreement = author.root / "agreement"
    agreement.write_bytes(compact(sign(processor, "trial/terms/1", terms)))
    working = jo.root / "working-copy"
    working.write_bytes(download.read_bytes())
    request = {"id": guid(), "picture": picture, "recipient": pinned,
               "copy": digest(working.read_bytes()), "terms": digest(agreement.read_bytes())}
    inbox = jo.root / "request"
    issued = author.root / "issued"
    activity = []

    def send():
        # The journal, separate from optional activity, guards this one dispatch.
        with issued.open("xb") as output:
            output.write(compact(request))
        inbox.write_bytes(compact(request))
        activity.append("Request Deletion")

    def review(**evidence):
        sent = json.loads(issued.read_bytes()) if issued.exists() else None
        return deletion_review(pinned, json.loads(agreement.read_bytes()), sent, **evidence)

    assert "request" not in review()
    send()
    assert review()["answer"] == "awaiting reply"
    print("Processor fixture · Request Deletion sent · awaiting reply", flush=True)
    received = json.loads(inbox.read_bytes())
    assert received == request
    working.unlink()
    report = sign(processor, "trial/response/1", {
        "request": digest(compact(received)), "statement": "I deleted my working copy"
    })
    # Lose the reply before it reaches the requester. The recipient retains
    # the original statement. Reading it later requires no second request.
    saved = jo.root / "response"
    saved.write_bytes(compact(report))
    lost = review(lost=True)
    assert "statement" not in lost and lost["answer"] == "no reply, deletion unknown"
    print("Processor fixture ·", lost["answer"], flush=True)
    activity.clear()
    assert review(lost=True) == lost
    try:
        send()
    except FileExistsError:
        pass
    else:
        raise AssertionError("clearing activity authorized a duplicate request")
    assert not activity and inbox.read_bytes() == compact(request)
    reply = json.loads(saved.read_bytes())
    try:
        deletion_review(pinned, json.loads(agreement.read_bytes()), {**request, "id": guid()}, reply)
    except ValueError as error:
        assert str(error) == "different deletion request"
    else:
        raise AssertionError("accepted a report for another request")
    confirmed = review(receipt=reply)
    assert confirmed["statement"] == "I deleted my working copy" and not working.exists()
    assert confirmed["obligation"] == terms["obligation"] and confirmed["other_copies"] == "unknown"
    assert digest(download.read_bytes()) == request["copy"]
    print("Processor fixture · recipient statement", repr(confirmed["statement"]), "· separate obligation",
          repr(confirmed["obligation"]), "· Jo's download survives", flush=True)
