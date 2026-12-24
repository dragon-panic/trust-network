"""Generate deterministic identity resource examples with the Python wire implementation."""
import json
from pathlib import Path
import sys

from wire import compact, digest, identity, require, sign, verify


def vectors(proof):
    archive = json.loads(Path(__file__).with_name("vectors.json").read_bytes())
    mira = {"id": archive["actor"]["id"], "seed": list(range(32))}
    require(identity(mira) == archive["actor"], "wrong test wallet")
    network = {"id": archive["introduction"]["body"]["network"]["id"], "seed": [55] * 32}
    body = dict(archive["introduction"]["body"], network=identity(network))
    ordinary = sign(mira, "ncs/connect/2", body)
    require(ordinary == archive["introduction"], "wrong archive introduction")
    require(digest(compact(ordinary)) == archive["introduction_reference"], "wrong introduction reference")
    printer = {"id": [9] * 16, "seed": [9] * 32}
    inventory = archive["inventory"]
    receipt = verify(inventory, "archive/inventory/1", archive["host"], inventory["body"])
    require(digest(compact(receipt)) == archive["inventory_reference"], "wrong inventory")
    resource = {"Reference": "Proof"}
    proof_schema = "printer/proof-bytes/1"
    profile = sign(printer, "authorization/profile/2", {
        "name": "printer/proofs/1",
        "subjects": ["Identity"],
        "resources": [{"resource": resource, "key": {
            "sha256/raw-bytes/1": {"input_schema": proof_schema}}}],
        "operations": [{"permission": {"Query": "ViewProof"}, "resource": resource,
                        "event_schema": None, "requires": [], "optional": [],
                        "produces": [proof_schema]}]})

    subject, collection = mira["id"], [3] * 16

    def commitment(content):
        if content == "Removed":
            return {}
        value = bytes(content["Value"] if "Value" in content else content["Document"]["value"])
        return {"inline": {"length": len(value), "sha256": digest(value)}}

    def record(key, schema, revision, content):
        item = {"collection": {"subject": subject, "collection": collection}, "key": key}
        return sign(mira, "ids/record/2", {"item": item, "schema": schema,
                                          "revision": revision, "content": content,
                                          **commitment(content)})

    def value(body):
        return {"Value": list(compact(body))}

    edition = sign(printer, "media/archive-webm-av1-opus/1", {
        "title": "The ferry", "root": digest(b"ferry"),
        "segments": [{"bytes": 188, "duration_us": 1000000}]})
    entry = {"edition_schema": "media/archive-webm-av1-opus/1", "edition": digest(compact(edition)),
             "note": "Watch on Sunday"}
    key = digest(b"watch later")
    schema = "media/watchlist-entry/1"
    watch = record(key, schema, 1, value(entry))
    pin = {"item": watch["body"]["item"], "schema": schema, "revision": 1,
           "digest": digest(compact(watch))}
    removal = record(key, schema, 2, "Removed")
    filing = record(archive["inventory_reference"], "archive/inventory/1", 1, value(receipt))
    proof_key = digest(proof)

    route = {"method": "tn-route/1", "endpoint": "016639c7-e80b-4c39-b135-a68029375a10"}
    registration = sign(mira, "irs/service-registration/1", {
        "network": network["id"], "subject": subject, "credential_revision": 2,
        "profile": "printer/proofs/1", "methods": [
            {"method": "local-fifo/1", "endpoint": "/run/printer"}, route], "revision": 3})

    def answer(nonce, assignment):
        lookup = {"nonce": [nonce] * 16, "subject": subject,
                  "collection": collection if assignment else None}
        return [lookup, sign(network, "irs/resolution/1", {
            "request": digest(compact(lookup)), "credential": identity(mira),
            "credential_revision": 2, "assignment": assignment,
            "service_revision": 0 if assignment else 3, "services": [] if assignment else [registration]})]

    first = {"id": subject, "seed": [33] * 32}
    recovered = {"id": subject, "seed": [34] * 32}
    enrollment = sign(first, "irs/registration/1", {
        "network": network["id"], "recovery": identity(network)})

    def change(previous, new, approver, revision):
        body = {"network": network["id"], "previous": identity(previous),
                "next": identity(new), "expected_revision": revision}
        return {"approval": sign(approver, "irs/key-change/1", body),
                "possession": sign(new, "irs/key-change/1", body)}

    history_request = {"challenge": [11] * 16, "subject": subject}
    history = sign(network, "irs/key-history/1", {
        "challenge": history_request["challenge"], "initial": identity(first),
        "registration": digest(compact(enrollment)), "recovery": enrollment,
        "changes": [change(first, mira, first, 1), change(mira, recovered, network, 2)]})

    document = sign(printer, "ids/schema/1", {
        "name": "calendar/event/1", "encoding": {"Json": {"type": "object",
        "properties": {"title": {"type": "string"}}, "required": ["title"]}}, "relations": {}})
    event = record(digest(b"screening"), "calendar/event/1", 1, {"Document": {
        "definition": digest(compact(document)), "value": list(compact({"title": "Friday"}))}})
    linked = record(digest(b"notes"), "journal/note/1", 1, {"Document": {
        "definition": None, "links": [
            {"name": "entry", "target": {"Revision": pin}},
            {"name": "event", "target": {"Address": {
                "item": event["body"]["item"], "schema": event["body"]["schema"]}}}],
        "value": list(b"See you there")}})
    listing = {"nonce": [7] * 16, "subject": subject, "after": None}
    assignments = sign(network, "irs/assignments/1", {"request": digest(compact(listing)),
        "owner": identity(mira), "entries": [{"Unresolved": collection}], "next": None})
    restricted = sign(mira, "ncs/connect/2", {
        "profile": "trust-internet/circuit-json-secretbox-restricted/1",
        "service_profile": "ids/2", "network": identity(network), "service": archive["host"],
        "recipient": archive["introduction"]["body"]["recipient"]})
    collection_scope = {"Reference": ["IdsCollection", digest(compact(
        ["ids/collection/1", subject, collection]))]}

    def limit(profile, entries):
        return {"schema": "ncs/limit/1", "service_profile": profile, "capabilities": entries}

    observe = limit("ids/2", [
        [{"Subscribe": "CollectionChanged"}, collection_scope, "ids/change/1"],
        [{"Query": "List"}, collection_scope, None]])
    editions = limit("collection/1", [
        [{"Subscribe": "EditionPublished"}, {"Id": ["Collection", collection]}, "collection/release/1"]])
    return {
        "document": document, "event": event, "linked": linked, "assignments": [listing, assignments],
        "owner": identity(mira), "host": archive["host"], "printer": identity(printer),
        "profile": profile, "proof_scope": {"Reference": ["Proof", proof_key]},
        "proof_item_scope": {"Reference": ["IdsItem", digest(compact(
            ["ids/item/1", subject, collection, proof_key]))]},
        "collection_scope": collection_scope,
        "restricted": restricted, "restricted_reference": digest(compact(restricted)),
        "observe": observe, "accepted": {"Ok": observe}, "editions": editions,
        "edition": edition, "entry": watch,
        "pin": record(digest(b"bookmark"), "ids/exact/1", 1, value(pin)),
        "removal": removal, "removal_reference": digest(compact(removal)),
        "filing": filing, "filing_reference": digest(compact(filing)),
        "network": identity(network), "key_answer": answer(5, None),
        "key_history": [history_request, history, identity(recovered)],
        "statuses": [sign(network, "irs/subject-status/1", {
            "subject": subject, "revision": n, "status": status})
            for n, status in enumerate(("Suspended", "Active", "Expelled"), 1)],
        "collection_answer": answer(6, {"collection": collection, "locator": {
            "ids": archive["host"], "access_point": compact(route).decode()}, "revision": 7}),
    }


if __name__ == "__main__":
    proof = sys.argv[1].encode() if len(sys.argv) > 1 else b"first proof"
    sys.stdout.buffer.write(compact(vectors(proof)) + b"\n")
