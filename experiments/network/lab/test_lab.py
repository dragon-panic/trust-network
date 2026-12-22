"""Run offline with python3 -B experiments/network/lab/test_lab.py."""
import hashlib
import json
import os
import shutil
import tempfile
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tests/netlab/workloads"))
import check
import guest
import note


HERE = Path(__file__).parent


class NoteComparison(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.directory = Path(scratch.name)
        for name in ("fifo.log", "note-veth.jsonl", "note-tun.jsonl", "note-tap.jsonl"):
            for suffix in ("", ".exit"):
                shutil.copyfile(HERE / (name + suffix), self.directory / (name + suffix))

    def test_comparison_requires_every_medium_and_exit(self):
        build, elapsed = check.compare(self.directory)
        lines = (self.directory / "fifo.log").read_text().splitlines()
        self.assertIn("Acceptance build " + build, lines)
        self.assertEqual(elapsed["fifo"], json.loads(lines[-1].removeprefix("tn-note "))["elapsed_ms"])
        for medium in ("veth", "tun", "tap"):
            records = map(json.loads, (self.directory / f"note-{medium}.jsonl").read_text().splitlines())
            times = {row["event"]: row["ms"] for row in records}
            self.assertEqual(elapsed[medium], times["note"] - times["ready"])
        status = self.directory / "note-tun.jsonl.exit"
        status.write_text("1")
        with self.assertRaises(ValueError):
            check.compare(self.directory)
        status.unlink()
        with self.assertRaises(FileNotFoundError):
            check.compare(self.directory)
        status.write_text("0")
        tun = self.directory / "note-tun.jsonl"
        tun.unlink()
        with self.assertRaises(FileNotFoundError):
            check.compare(self.directory)
        shutil.copyfile(self.directory / "note-tap.jsonl", tun)
        with self.assertRaisesRegex(ValueError, "topology"):
            check.compare(self.directory)

    def test_consistently_wrong_outcome_still_fails(self):
        for name in ("fifo.log", "note-veth.jsonl", "note-tun.jsonl", "note-tap.jsonl"):
            path = self.directory / name
            original = path.read_text()
            live = json.dumps(["live", "item"])
            self.assertEqual(original.count(live), 1)
            path.write_text(original.replace(live, json.dumps(["live", "allowed"])))
        with self.assertRaisesRegex(ValueError, "unexpected reader live at withdrawn"):
            check.compare(self.directory)

    def test_probe_alone_cannot_replace_a_live_fifo(self):
        path = self.directory / "fifo.log"
        original = path.read_text()
        path.write_text(original.split("\n", 1)[1])
        with self.assertRaises(ValueError):
            check.compare(self.directory)
        prefix, record = original.split("tn-note ")
        for change in ({"fifo": False}, {"elapsed_ms": False}):
            path.write_text(prefix + "tn-note " + json.dumps(json.loads(record) | change))
            with self.assertRaises(ValueError):
                check.compare(self.directory)

    def test_changed_or_incomplete_trial(self):
        name = "note-tap.jsonl"
        source = (self.directory / name).read_text().splitlines()
        for change in ("missing", "order", "revision", "digest", "script", "manifest",
                       "success", "disconnect", "traffic", "callback", "clock",
                       "resolve", "signature", "receipt", "range"):
            with self.subTest(change=change):
                records = list(map(json.loads, source))
                stages = {r["stage"]: r for r in records if r["event"] == "checked"}
                granted = stages["granted"]
                if change == "missing":
                    records.remove(granted)
                elif change == "order":
                    a = records.index(granted)
                    records[a], records[a+1] = records[a+1], records[a]
                elif change == "revision":
                    granted["reader"][1][1] = 2
                elif change in ("digest", "script", "manifest"):
                    files = next(r for r in records if r["event"] == "artifacts")["digests"]
                    files["tn" if change == "digest" else change] = "b" * 64
                elif change == "traffic":
                    next(r for r in records if r["event"] == "traffic")["rx_bytes"] = 0
                elif change == "clock":
                    ready = next(r["ms"] for r in records if r["event"] == "ready")
                    for record in records:
                        record["ms"] = min(record["ms"], ready)
                elif change in ("resolve", "signature", "receipt", "range"):
                    pair = next(pair for row in stages.values() for pair in row["reader"] if pair[0] == change)
                    pair[1] = "invalid"
                elif change == "callback":
                    granted["reader"].remove(["callback", "refused"])
                else:
                    stages["withdrawn"]["reader"][0][1] = "unavailable" if change == "disconnect" else "allowed"
                (self.directory / name).write_text("\n".join(map(json.dumps, records)) + "\n")
                with self.assertRaises(ValueError):
                    check.compare(self.directory)

    def test_guest_requires_read_only_mounts_and_a_complete_build(self):
        names = ("tn", "tn-node", "tn-agent", "note-reader")
        for name in names:
            (self.directory / name).write_bytes(b"program")
        files = dict.fromkeys(names, hashlib.sha256(b"program").hexdigest())
        (self.directory / "manifest.json").write_text(json.dumps(files))
        with patch.object(Path, "is_mount", return_value=True):
            with self.assertRaisesRegex(RuntimeError, "read-only"):
                note.artifacts(self.directory)
            with patch("os.statvfs") as stat:
                stat.return_value.f_flag = os.ST_RDONLY
                self.assertEqual(note.artifacts(self.directory)["tn"], files["tn"])
                (self.directory / "tn").write_bytes(b"changed")
                with self.assertRaisesRegex(RuntimeError, "mixed"):
                    note.artifacts(self.directory)
                (self.directory / "note-reader").unlink()
                with self.assertRaises(FileNotFoundError):
                    note.artifacts(self.directory)


class Lab(unittest.TestCase):
    def test_external_guests_require_an_isolated_direct_route(self):
        network = "10.77.3.0/30"
        name, address, peer = "ens3", "10.77.3.1", "10.77.3.2"
        line = {"ifname": name, "flags": ["UP", "LOWER_UP"], "link_type": "ether",
                "addr_info": [{"family": "inet", "local": address, "prefixlen": 30}]}
        route = {"dev": name, "dst": network}
        sample = dict(device=name, address=address + "/30", neighbor=peer,
                      interfaces=[{"ifname": "lo"}, line], routes=[route],
                      selected=[{"dev": name, "prefsrc": address}], forwarding=[0, 0])
        self.assertEqual(guest.validate(**sample)["owner"], "guest")
        tap = {**line, "linkinfo": {"info_kind": "tun", "info_data": {"type": "tap"}}}
        self.assertEqual(guest.validate(**(sample | {"interfaces": [{"ifname": "lo"}, tap]}))["kind"], "tap")
        for changes in [
            dict(interfaces=[*sample["interfaces"], {"ifname": "outside"}]),
            dict(forwarding=[0, 1]), dict(forwarding=[1, 0]), dict(device="wrong"),
            dict(routes=[route, {"dst": "default"}]), dict(neighbor=address),
            dict(forwarding=[]), dict(routes=[{**route, "gateway": peer}]),
            dict(selected=[{"dev": name, "prefsrc": peer}]),
            dict(interfaces=[{"ifname": "lo"}, {**line, "flags": ["UP"]}]),
            dict(selected=[{"dev": "lo", "prefsrc": address}]),
        ]:
            with self.assertRaises(ValueError):
                guest.validate(**(sample | changes))

    def test_recordings(self):
        for medium in ["veth", "tun", "tap", "mixed"]:
            with (HERE / f"probe-{medium}.jsonl").open() as stream:
                self.assertEqual(check.verify(stream, medium), (34, 27))
            for mode in ["quic", "note", "relay", "screen-a", "screen-b", "screen-exit",
                         "race", "capacity"]:
                if mode in ("quic", "note") and medium == "mixed":
                    continue
                args = {mode: True}
                if mode.startswith("screen-"):
                    args = dict(screen={"screen-a": "A", "screen-b": "B", "screen-exit": "relay"}[mode])
                with self.subTest(medium=medium, mode=mode):
                    with (HERE / f"{mode}-{medium}.jsonl").open() as stream:
                        check.verify(stream, medium, **args)

    def test_changed_bill_early_traffic_missing_receipt_and_false_completion(self):
        original = (HERE / "screen-a-mixed.jsonl").read_text().splitlines()
        for event, adjustment in [("bill", {"nanocents": 1}), ("resumed", {"dispatch_recovered": False}),
                                  ("replacement", {"same_output": False}), ("withdrawn", {"accepted": 0}),
                                  ("paused", {"authorized": True}), ("traffic", {"tx_bytes": 9000})]:
            records = [json.loads(line) for line in original]
            row = next(row for row in records if row["event"] == event
                       and (event != "traffic" or row["phase"] == "paused" and row["link"] == "C"))
            row.update(adjustment)
            with self.assertRaises(ValueError):
                check.verify(map(json.dumps, records), "mixed", screen="A")
        with self.assertRaises(ValueError):
            check.verify(original[:-1], "mixed", screen="A")


if __name__ == "__main__":
    unittest.main()
