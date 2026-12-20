"""Run offline with python3 -B experiments/network/lab/test_lab.py."""
import json
from pathlib import Path
import unittest

import check
import guest


HERE = Path(__file__).parent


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
