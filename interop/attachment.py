"""Deterministic invitation and access examples. Certificate octets are opaque test data."""
import sys
import uuid

from wire import compact, digest, identity, sign


def vectors():
    network = {"id": [1] * 16, "seed": [11] * 32}
    storage = {"id": [2] * 16, "seed": [22] * 32}
    temporary = {"id": [3] * 16, "seed": [33] * 32}
    issuer = identity(network)
    peer = b"reader certificate"

    def service(wallet, destination, profile, cert):
        return sign(wallet, "tn/service-transport/1", {
            "network": issuer, "destination": destination, "profile": profile,
            "certificate": list(cert), "from": 100, "until": 200})

    directory = service(network, network["id"], "identity-directory/1", b"irs")
    attachment = service(network, network["id"], "attachment/1", b"irs")
    ids = service(storage, [4] * 16, "ids/2", b"ids")
    contact = sign(network, "tn/direct-services/1", {
        "addresses": {"directory": "10.77.3.2:44443", "storage": "10.77.3.2:44444"},
        "attachment": attachment,
        "directory": {"neighbor": [91], "binding": directory},
        "storage": {"neighbor": [92], "binding": ids}})
    invitation = {"format": "tn/invitation/2", "issuer": issuer,
                  "bootstrap": {"method": "tn-route/1",
                                "endpoint": str(uuid.UUID(bytes=bytes(network["id"])))},
                  "enrollment": {"id": [5] * 16, "expires": 180}, "contact": contact}
    access = sign(network, "tn/reader-access/1", {
        "nonce": [6] * 16, "session": identity(temporary), "peer": digest(peer),
        "contact": digest(compact(contact)), "storage": identity(storage),
        "from": 110, "until": 200})
    return {"invitation": invitation, "fingerprint": digest(compact(invitation)), "access": access}


if __name__ == "__main__":
    sys.stdout.buffer.write(compact(vectors()) + b"\n")
