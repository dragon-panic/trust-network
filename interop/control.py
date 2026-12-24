"""Authenticated market client using a pinned provider command."""
import time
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
    def __init__(self, route, wallet, pattern="Command", service_profile="content-archive/3"):
        self.pattern = pattern
        self.host = route["host"]
        self.process = subprocess.Popen(route["command"], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        self.seq = 0
        try:
            public, private = c.create_string_buffer(32), c.create_string_buffer(32)
            require(sodium.crypto_box_keypair(public, private) == 0, "keypair failed")
            body = {"profile": PROFILE, "service_profile": service_profile, "network": credential(route["network"]), "service": credential(route["host"]),
                    "recipient": list(public.raw)}
            intro = sign(wallet, "ncs/connect/2", body)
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
        return self.response(packet(self.process.stdout))

    def market(self, name, body):
        self.pattern = "Query" if name in ("GraphQuoteV1","StorageQuote","Status","Have","StockQuote","DeliveryQuote","ManifestV1","CoverageV1","RangeV1") else "Command"
        return self.call(name,body)

    def describe(self, width, addresses):
        require(width in (32, 64) and 0 < len(addresses) <= width, "invalid group")
        raw = b"archive/group/1" + bytes([width, len(addresses)])
        key = digest(raw + b"".join(octets(h, 32) for h in addresses))
        reply = self.market("Describe", {"id":key, "width":width, "hashes":addresses})
        require(reply == {"Described":key}, "unconfirmed group")

    def quote(self, address, stock=False, manifest=False):
        operation = "ManifestV1" if manifest else "StockQuote" if stock else "DeliveryQuote"
        signed = self.market(operation, address)["DeliveryQuote"]
        supply = signed["body"]["supply"]
        require(supply == "Stock" or (not stock and not manifest and supply == "OnDemand"), "invalid supply")
        block = fields(signed["body"]["block"],"hash","bytes")
        terms = fields(signed["body"]["terms"],"offer","payout","price","expires")
        require(block["hash"]==address and 0 < block["bytes"] <= (2344 if manifest else 262144) and
                terms["price"]==0 and terms["expires"]>time.time(),"unexpected terms")
        return verify(signed,"archive/delivery-quote/2",self.host,{"block":block,"supply":supply,"terms":terms})

    def fetch(self, wallet, quote, order):
        block = quote["body"]["block"]
        data = bytearray()
        evidence = None
        while len(data)<block["bytes"]:
            req = {"order":order,"quote":quote,"offset":len(data)}
            part = self.market("Fetch",req)["Part"]
            signed = part["dispatch"]
            served = signed["body"]["served"]
            checked = verify(signed,"archive/dispatched/1",self.host,
                      {"buyer":wallet["id"],"order":order,"quote":digest(compact(quote)),
                       "block":block,"served":served})
            require(served<quote["body"]["terms"]["expires"] and (evidence is None or evidence==checked)
                    and part["offset"]==len(data),"dispatch mismatch")
            evidence = checked
            data.extend(octets(part["bytes"],min(131072,block["bytes"]-len(data))))
        require(digest(data)==block["hash"],"wrong digest")
        return bytes(data), evidence


def fields(obj,*keys):
    return {key:obj[key] for key in keys}


def retain(route, owner, blobs, through, agreement=None):
    data = {bytes(digest(b)):b for b in blobs}
    blocks = [{"hash":list(h),"bytes":len(data[h])} for h in sorted(data)]
    r = {"agreement":agreement or guid(),"customer":owner["id"],"blocks":blocks,"through":through}
    with Client(route,owner) as c:
        signed = c.market("StorageQuote",r)["StorageQuote"]
        terms = fields(signed["body"]["terms"],"offer","payout","price","expires")
        require(terms["price"]==0 and terms["expires"]>time.time(),"unexpected storage terms")
        quote = verify(signed,"archive/storage-quote/1",c.host,{"retention":r,"terms":terms})
        missing = c.market("Accept",quote)["Staging"]["missing"]
        for h in missing:
            blob = data[bytes(h)]
            for offset in range(0,len(blob),131072):
                part = {"agreement":r["agreement"],"hash":h,"offset":offset,"bytes":list(blob[offset:offset+131072])}
                require(c.market("Put",part)=="Stored","upload rejected")
        signed = c.market("Finish",r["agreement"])["Inventory"]
        return verify(signed,"archive/inventory/1",c.host,{"quote":digest(compact(quote)),
                    "inventory":r,"bytes":sum(map(len,data.values()))})
