"""Exercise the installed Screenings guest against disposable local media services."""
from contextlib import contextmanager
from pathlib import Path
import json
import os
import shutil
import signal
import subprocess
import sys
import tempfile
import time

sys.dont_write_bytecode = True
from prepare import BIN, HERE, WALLET, command, prepare
from media.host import until, watch_reads
from media.test import build_trial


@contextmanager
def desktop(player, folder):
    args = [player / "tn-app", "--line", "--packages", HERE.parents[1] / "applications/guest-kit/fixtures",
            "--profile", folder / "profile", "--shortcut", "Screenings",
            "--screening-service", folder]
    with subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE, bufsize=0) as child:
        def send(events, marker):
            child.stdin.write(events.encode())
            return until(child, marker.encode())
        try:
            send("enter\n", "Browse screenings")
            yield send, child
            child.stdin.write(b"quit\n")
            assert child.wait(timeout=3) == 0
        finally:
            if child.poll() is None:
                child.kill()


def config(root, name, delivery):
    folder = root / name
    folder.mkdir(mode=0o700)
    (folder / "service.json").write_text(json.dumps(dict(network=str(root / "village"),
                                                        viewer="jo", publisher="mira",
                                                        delivery=delivery)))
    return folder


def source(pid):
    def children(parent):
        return Path(f"/proc/{parent}/task/{parent}/children").read_text().split()

    for player in children(pid):
        if Path(f"/proc/{player}/exe").resolve().name == "tn-present":
            for child in children(player):
                if Path(f"/proc/{child}/exe").resolve().name == "tn-screen":
                    return int(child)
    raise AssertionError("no active live source")


def archive(root, player):
    def fixture(*args):
        return command(root, "service-fixture", *args)

    edition = fixture("publish", "village", "source2/film.m3u8", "Lanterns", "edition").decode().strip()
    fixture("list", "village", "catalog-b", "edition")
    terms = dict(catalog="catalog-b", archive="archive", bytes=4000000, rate=10)
    folder = config(root, "metered", {"Archive": terms})
    with desktop(player, folder) as (send, child):
        with watch_reads(root / WALLET) as read:
            out = send("activate 1\nno\n", "Denied")
            assert b"Lanterns" not in out and not read()
            send("activate 1\nyes\n", "Lanterns")
            assert read()
        item, = folder.glob(f"*/{edition}")
        member = item / "archive.pass"
        receipts = item / "receipts"

        def status():
            return json.loads(fixture("status", member, receipts, "village/attachment.json", WALLET,
                                    "--", BIN / "trust-share", "serve", "village"))

        send("activate 2\nnext\nenter\nyes\n", "Proposed 4000000")
        send("activate 2\nnext\nnext\nenter\nno\n", "Denied")
        assert not member.exists()
        send("activate 2\nnext\nnext\nenter\nyes\n", "Membership issued")
        send("activate 2\nnext\nenter\nyes\n", "maximum 40000000")
        send("activate 2\nenter\nno\n", "Denied")
        send("activate 2\nenter\nyes\nno\n", "Denied")
        assert status()["archive"]["body"]["dispatched_bytes"] == 0
        # A changed price between the two decisions invalidates the whole request.
        cfg = folder / "service.json"
        original = cfg.read_text()
        send("activate 2\nenter\nyes\n", "Authorize delivery charges")
        cfg.write_text(original.replace('"rate": 10', '"rate": 11'))
        send("yes\n", "Failed")
        cfg.write_text(original)
        assert status()["archive"]["body"]["dispatched_bytes"] == 0
        # Break the actual source while it is feeding the virtual devices.
        send("activate 2\nenter\nyes\nyes\n", "Playing Lanterns")
        os.kill(source(child.pid), signal.SIGKILL)
        until(child, b"Playback unavailable")
        partial = status()
        acknowledged = partial["locally_acknowledged_bytes"]
        assert acknowledged > 0 and partial["clearing"]["body"]["accrued_picodollars"] == 0
        send("activate 2\nnext\nnext\nnext\nenter\nyes\n", "Dispatched")
        send("activate 2\nnext\nnext\nnext\nnext\nenter\nno\n", "Denied")
        assert status()["clearing"]["body"]["accrued_picodollars"] == 0
        for _ in range(2):
            send("activate 2\nnext\nnext\nnext\nnext\nenter\nyes\n", f"Matched {acknowledged}")
            assert status()["clearing"]["body"]["accrued_picodollars"] == acknowledged * 10
    with desktop(player, folder) as (send, _):
        send("activate 1\nyes\nactivate 2\nenter\nyes\nyes\n", "Playing Lanterns")
        send("pause\n", "Paused Lanterns")
        send("seek 2\nno\n", "Paused Lanterns")
        send("seek 2\nyes\n", "Playing Lanterns  00:02")
        send("wait\n", "Playback complete")
        send("activate 2\nnext\nnext\nnext\nnext\nenter\nyes\n", "Matched")
        result = status()
        total = result["locally_acknowledged_bytes"]
        assert acknowledged < total <= result["archive"]["body"]["dispatched_bytes"] <= terms["bytes"]
        assert result["clearing"]["body"]["accrued_picodollars"] == total * 10
        assert any(c["first_segment"] == 2 and c["next_segment"] == 4 for c in result["checkpoints"])
        fixture("withdraw", "village", member)
        send("activate 2\nenter\nyes\nyes\nwait\n", "Playback unavailable")
        assert status()["locally_acknowledged_bytes"] == total
    print(f"Archive interrupted at {acknowledged} acknowledged bytes, replay and seek reconciled "
          f"{total} bytes at {total * 10} picodollars. Withdrawal blocked replay.", flush=True)


def households(root, player):
    folder = config(root, "indexed", {"Households": dict(cap=2000, max_credits=100)})
    shutil.copy(root / "offer2", folder / "offer")
    shutil.copy(root / "library/2/edition", folder / "edition")
    hosts = [json.loads((root / name / "offer.json").read_bytes()) for name in ("alice", "bob", "carol")]
    suppliers = folder / "suppliers"
    suppliers.write_text(json.dumps(hosts))

    def balance():
        return json.loads(command(root, "trust-share", "swarm", "balance", "village", "jo"))["available"]

    with desktop(player, folder) as (send, _):
        send("activate 1\nyes\n", "The ferry")
        send("activate 2\nnext\nenter\nyes\n", "Membership 100 credits")
        send("activate 2\nnext\nnext\nenter\nyes\nno\n", "Denied")
        assert balance() == 10000
        for _ in range(2):
            send("activate 2\nnext\nnext\nenter\nyes\nyes\n", "Membership confirmed")
            assert balance() == 9900
        send("activate 2\nenter\nyes\n", "Authorize delivery charges")
        suppliers.write_text(json.dumps(hosts[1:]))
        send("yes\n", "Failed")
        assert balance() == 9900
    with desktop(player, folder) as (send, _):
        send("activate 1\nyes\n", "The ferry")
        review = send("activate 2\nenter\n", "y Allow once")
        assert review.count(b"Supplier ") == 2
        send("yes\nyes\nwait\n", "Playback complete")
        session, = folder.glob("*/*/receipts")

        def status():
            return json.loads(command(root, "service-fixture", "screen-status", session))

        first = status()
        paid = first["spending"]
        assert 0 < paid["posted"] == paid["allocated"] <= 2000
        assert paid["verified_bytes"] > 0 and len(paid["transfers"]) > 1
        assert first["progress"][0]["next_segment"] == 4
        assert balance() == 9900 - paid["posted"]
        send("activate 2\nnext\nnext\nnext\nenter\nyes\n", f'Verified {paid["verified_bytes"]}')
        send("activate 2\nnext\nnext\nnext\nnext\nenter\nyes\n", f'Verified {paid["verified_bytes"]}')
        send("activate 2\nenter\nyes\nyes\nwait\n", "Playback complete")
        assert status()["spending"] == paid and balance() == 9900 - paid["posted"]
    print(f'Indexed screening verified {paid["verified_bytes"]} bytes in {len(paid["transfers"])} '
          f'orders for {paid["posted"]} delivery credits. Membership cost 100. Replay added zero.', flush=True)


if __name__ == "__main__":
    os.umask(0o077)
    if "TN_APP_BIN" in os.environ:
        player = Path(os.environ["TN_APP_BIN"])
    else:
        player, _ = build_trial()
    with tempfile.TemporaryDirectory() as work:
        root = Path(work)
        prepare(root, root / "library", live=True)
        archive(root, player)
        households(root, player)
