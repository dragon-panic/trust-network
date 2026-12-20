"""Independent signed records from the workshop, delegate, NCS and carrier."""
import sys

from wire import compact, digest, identity, sign


def vectors():
    treasurer, buyer, provider, manager = [
        {"id": [n] * 16, "seed": [n * 11] * 32} for n in range(1, 5)]
    delegation = sign(treasurer, "tn/transit-budget/1", {
        "scope": [5] * 16, "buyers": [identity(buyer)], "providers": [identity(provider)],
        "max_nanocents": 20000000000, "from": 10, "until": 100})
    offer = sign(provider, "tn/transit-offer/1", {
        "pool": [6] * 16, "version": 1,
        "share": {"floor_bps": 10000000, "ceiling_bps": 100000000, "weight": 1},
        "meter": "DownstreamAcceptedBytes", "cents_per_gb": 5,
        "max_bytes": 4000000000, "from": 10, "until": 100})
    purchase = sign(buyer, "tn/transit-acceptance/1", {
        "request": [7] * 16, "offer": digest(compact(offer)),
        "delegation": digest(compact(delegation)), "beneficiary": identity(treasurer),
        "bytes": 4000000000, "until": 99})
    commitment = sign(treasurer, "tn/transit-commitment/1", {
        "order": {"offer": offer, "purchase": purchase}, "at": 11})
    grant = sign(provider, "tn/transit-allocation/1", {
        "commitment": commitment, "manager": identity(manager), "upstream_limit": 1048576})
    command = sign(manager, "tn/transit-path/1", {
        "allocation": digest(compact(grant)), "laptop": digest(b"laptop"),
        "destination": digest(b"workshop"), "generation": 8, "until": 90})
    installed = sign(provider, "tn/transit-installation/1", {"instruction": command, "installed": 12})
    final = sign(provider, "tn/transit-final-usage/1", {
        "acceptance": digest(compact(purchase)), "bytes": 3000000000, "at": 92})
    return {"delegation": delegation, "grant": grant, "installed": installed, "reading": final}


if __name__ == "__main__":
    sys.stdout.buffer.write(compact(vectors()) + b"\n")
