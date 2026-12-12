"""Exercise any pinned endpoint using only signed inventory, actor wallets and the public protocol."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from threading import Barrier

from control import Client, Denied, grant, load
from wire import digest, packet


def exercise(case, route, owner, reader, stranger):
    root = route["retention"]["body"]["root"]
    req = {"root": root, "address": root}

    def call(wallet, name, body):
        with Client(route, wallet) as client:
            return client.call(name, body)

    def result(client, request=req, operation="ReadBlock"):
        try:
            block = client.call(operation, request)
        except Denied as err:
            return "denied" if str(err) else "empty error"
        return "verified" if digest(bytes(block)) == request["address"] else "incorrect bytes"

    def install(limit):
        g = grant(route, reader["id"], limit)
        call(owner, "GrantDelivery", g)
        return g

    # Calibrate the ciphertext length with a separately funded grant.
    install(65576)
    block = call(reader, "ReadBlock", req)
    assert digest(bytes(block)) == root
    size = len(block)

    if case == "race":
        install(size)
        gate = Barrier(2, timeout=15)
        def compete(_):
            with Client(route, reader) as client:
                gate.wait()
                return result(client)
        with ThreadPoolExecutor(max_workers=2) as pool:
            return sorted(pool.map(compete, range(2)))

    if case == "withdraw":
        g = install(2 * size)
        with Client(route, reader) as client:
            client.send_command("ReadBlock", req)
            delayed = packet(client.process.stdout)  # relay holds the committed, encrypted reply
            receipt = call(owner, "RevokeDelivery", g)
            assert call(owner, "RevokeDelivery", g) == receipt
            first = client.response(delayed)
            return ["verified" if digest(bytes(first)) == root else "incorrect bytes", result(client)]

    if case == "lost":
        g = install(2 * size)
        with Client(route, reader) as client:
            client.send_command("ReadBlock", req)
            assert packet(client.process.stdout)  # drop ciphertext before the client decodes it
        call(owner, "GrantDelivery", g)  # retrying authorization must preserve usage
        with Client(route, reader) as client:
            return [result(client), result(client)]

    if case == "scope":
        g = install(size)
        forged = grant(route, stranger["id"], size)
        with Client(route, stranger) as client:
            try:
                client.call("GrantDelivery", forged)
                forged_result = "accepted"
            except Denied:
                forged_result = "denied"
            outsider = result(client)
        with Client(route, reader) as client:
            foreign = result(client, dict(req, address=digest(b"outside this inventory")))
            good = result(client)
        call(owner, "RevokeDelivery", g)
        return [forged_result, outsider, foreign, good]

    if case == "bounds":
        retrieval = install(size)
        try:
            call(owner, "RevokeDelivery", dict(retrieval, byte_limit=size + 1))
            raise AssertionError("signed a withdrawal for altered terms")
        except Denied:
            pass
        call(owner, "RevokeDelivery", retrieval)
        call(owner, "GrantDelivery", dict(grant(route, reader["id"], size), purpose="Audit"))
        with Client(route, reader) as client:
            audit_only = result(client)
            sample = result(client, operation="AuditBlock")
            exhausted = result(client, operation="AuditBlock")
            call(owner, "GrantDelivery", dict(grant(route, reader["id"], size), through=0))
            expired = result(client)
            install(size)
            call(owner, "RevokeDelivery", retrieval)  # delayed withdrawal for the old reference
            return [audit_only, sample, exhausted, expired, result(client), result(client)]

    raise ValueError("unknown case")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("case", "route", "owner", "reader", "stranger"):
        parser.add_argument(arg)
    args = parser.parse_args()
    print(json.dumps(exercise(args.case, *map(load, [args.route, args.owner, args.reader, args.stranger]))))
