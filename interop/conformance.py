"""Exercise direct purchases, retention and replay across independent hosts."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from threading import Barrier
import time

from control import Client, Denied, load, retain
from wire import digest, guid, packet, verify


def exercise(case, route, owner, reader, stranger):
    address = route["retention"]["body"]["inventory"]["blocks"][0]["hash"]

    def rejected(call):
        try:
            call()
        except Denied as e:
            assert str(e)
            return "denied"
        raise AssertionError("expected rejection")

    if case == "merkle":
        from merkle import join, leaf, manifest
        data = leaf(bytes(32), bytes(24), bytes(4051))
        tail = leaf(bytes(32), bytes([1])*24, b"x")
        objects = {}
        root = manifest(objects, [bytes(digest(data))]*64 + [bytes(digest(tail))])
        repeated = join(objects, [(root, 64*4051+1)]*2, bytes(32))["root"]
        retain(route, owner, [data] + [bytes.fromhex(v) for v in objects.values()],
               int(time.time())+3600)
        with Client(route,reader) as c:
            path = {"root":root, "path":[]}
            coverage = c.market("CoverageV1",path)["CoverageV1"]
            mask = coverage["mask"]
            assert coverage["node"] == root and mask["all_nodes"]
            assert mask["complete"] == mask["presence"] == [1]+[0]*7
            request = {"root":root, "first":63, "count":2}
            stock = c.market("RangeV1", request)["RangeV1"]
            assert stock["held"] == [digest(data), None] and stock["range"] == request
            spans = dict(request, root=repeated, first=64)
            assert c.market("RangeV1", spans)["RangeV1"]["held"] == [None, digest(data)]
            nested = c.market("CoverageV1", {"root":repeated, "path":[1]})["CoverageV1"]
            assert nested["node"] == root and nested["mask"] == mask
            quote = c.quote(root, manifest=True)
            assert quote["body"]["terms"]["offer"] == mask["offer"] == stock["offer"]
            assert c.fetch(reader,quote,guid())[0] == bytes.fromhex(objects[bytes(root).hex()])
            invalid = rejected(lambda:c.market("RangeV1",dict(request, count=65)))
            return ["partial", "verified", invalid]

    if case == "race":
        gate = Barrier(2, timeout=15)
        def compete(wallet):
            with Client(route, wallet) as c:
                quote = c.quote(address)
                gate.wait()
                c.fetch(wallet, quote, guid())
                return "verified"
        with ThreadPoolExecutor(max_workers=2) as pool:
            return list(pool.map(compete,[reader,stranger]))

    if case == "retention":
        data = bytes([255])*262144
        r = retain(route,owner,[data],int(time.time())+3600)
        agreement = r["body"]["inventory"]["agreement"]
        with Client(route,owner) as c:
            again = c.market("Finish",agreement)["Inventory"]
            assert verify(again,"archive/inventory/1",c.host,r["body"])==r
        with Client(route,stranger) as c:
            assert c.market("Status",agreement)=="Absent"
            assert c.fetch(stranger,c.quote(digest(data),stock=True),guid())[0]==data
        return ["verified","verified"]

    if case == "lost":
        order = guid()
        with Client(route,reader) as c:
            quote = c.quote(address)
            c.pattern = "Command"
            c.send_command("Fetch",{"quote":quote,"order":order,"offset":0})
            assert packet(c.process.stdout)
        with Client(route,reader) as c:
            assert c.fetch(reader,quote,order)==c.fetch(reader,quote,order)
            other = route["retention"]["body"]["inventory"]["blocks"][1]["hash"]
            different = c.quote(other)
            return ["verified",rejected(lambda:c.fetch(reader,different,order))]

    if case == "scope":
        with Client(route,stranger) as c:
            agreement = route["retention"]["body"]["inventory"]["agreement"]
            absent = rejected(lambda:c.market("Finish",agreement))
            missing = rejected(lambda:c.quote(digest(b"unavailable")))
            rejected(lambda:c.describe(32, [address]))
            c.fetch(stranger,c.quote(address),guid())
            return [absent,missing,"verified"]

    if case == "bounds":
        with Client(route,reader) as c:
            q = c.quote(address)
            request = {"quote":q,"order":guid(),"offset":1}
            wrong_part = rejected(lambda:c.market("Fetch",request))
            request["offset"] = 0
            q["body"]["terms"]["expires"] += 1
            deadline = rejected(lambda:c.market("Fetch",request))
            q["body"]["terms"]["expires"] -= 1
            q["body"]["supply"] = "OnDemand"
            forged = rejected(lambda:c.market("Fetch",request))
            c.fetch(reader,c.quote(address),guid())
            return [wrong_part,deadline,forged,"verified"]
    raise ValueError("unknown case")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("case","route","owner","reader","stranger"):
        parser.add_argument(arg)
    args = parser.parse_args()
    print(json.dumps(exercise(args.case,*map(load,[args.route,args.owner,args.reader,args.stranger]))))
