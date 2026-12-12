"""Black-box archive client for the read profile and owner grant administration."""
import argparse
import ctypes as c
import json
from pathlib import Path
import subprocess

from wire import (PROFILE, compact, credential, decrypt, digest, encrypt, guid, octets,
                  packet, require, send, sign, sodium, verify)


def load(path):
    return json.loads(Path(path).read_bytes())


class Denied(ValueError):
    """A rejection returned by the endpoint."""


def outcome(obj):
    if "Err" in obj:
        raise Denied(obj["Err"])
    return obj["Ok"]


class Client:
    def __init__(self, route, wallet, pattern="Command"):
        self.pattern = pattern
        self.host = route["host"]
        self.process = subprocess.Popen(route["command"], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        self.seq = 0
        try:
            public, private = c.create_string_buffer(32), c.create_string_buffer(32)
            require(sodium.crypto_box_keypair(public, private) == 0, "keypair failed")
            body = {"profile": PROFILE, "network": route["network"], "service": credential(route["host"]),
                    "recipient": list(public.raw)}
            intro = sign(wallet, "ncs/connect/1", body)
            send(self.process.stdin, compact(intro))
            welcome = outcome(json.loads(packet(self.process.stdout)))
            raw = welcome["body"]
            expected = {"request": digest(compact(intro)), "circuit": list(octets(raw["circuit"], 16)),
                        "sealed_key": list(octets(raw["sealed_key"], 80))}
            require(expected == raw, "unrelated welcome")
            verify(welcome, "ncs/established/1", route["host"], expected)
            key = c.create_string_buffer(32)
            require(sodium.crypto_box_seal_open(key, bytes(expected["sealed_key"]), 80, public, private) == 0,
                    "invalid sealed key")
            self.key, self.circuit = key.raw, expected["circuit"]
        except BaseException:
            self.close()
            raise

    def close(self):
        self.process.stdin.close()
        self.process.stdout.close()
        self.process.wait(timeout=10)

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        self.close()

    def send_command(self, name, body):
        self.seq += 1
        send(self.process.stdin, encrypt(self.key, {"circuit": self.circuit, "sequence": self.seq,
            "pattern": self.pattern, "reply": False, "body": {name: body}}))

    def response(self, raw):
        result = decrypt(self.key, raw)
        require(result["circuit"] == self.circuit and result["sequence"] == self.seq and
                result["pattern"] == self.pattern and result["reply"] is True, "uncorrelated reply")
        return outcome(result["body"])

    def call(self, name, body):
        self.send_command(name, body)
        reply = self.response(packet(self.process.stdout))
        if name == "RevokeDelivery":
            terms = {k: body.get(k) for k in ("reference", "root", "reader", "purpose", "through", "byte_limit")}
            checked = verify(reply, "authorization/revoked/1", self.host, {
                "profile": "content-archive/1", "grant": digest(compact(terms))})
            require(checked == reply, "unrelated revocation receipt")
        return reply


def grant(route, reader, limit):
    inv = route["retention"]["body"]
    return {"reference": guid(), "root": inv["root"], "reader": reader, "purpose": "Retrieval",
            "through": inv["through"], "byte_limit": limit}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("route")
    parser.add_argument("owner_wallet")
    sub = parser.add_subparsers(dest="op", required=True)
    issue = sub.add_parser("grant")
    issue.add_argument("reader_pin")
    issue.add_argument("byte_limit", type=int)
    sub.add_parser("revoke").add_argument("saved_grant")
    args = parser.parse_args()
    route = load(args.route)
    g = (grant(route, load(args.reader_pin)["id"], args.byte_limit) if args.op == "grant"
         else load(args.saved_grant))
    with Client(route, load(args.owner_wallet)) as client:
        receipt = client.call("GrantDelivery" if args.op == "grant" else "RevokeDelivery", g)
    print(json.dumps(g if args.op == "grant" else receipt))
