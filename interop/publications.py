"""Independent home derivation and signed publication fixtures."""
import json
from uuid import UUID
from wire import compact, digest, identity, sign


def vector():
    publisher = {"id": list(range(16)), "seed": list(range(32))}
    network = [7] * 16
    collection = digest(b"tn-publications")[:16]
    item = {"collection": {"subject": publisher["id"], "collection": collection},
            "key": digest(b"home")}
    schema = "tn/publication/1"

    def guid(octets):
        return str(UUID(bytes=bytes(octets)))

    uri = (f'ids://{guid(network)}/{guid(publisher["id"])}/{guid(collection)}/'
           f'{bytes(item["key"]).hex()}?schema={schema}')
    document = {"title": "Field notes", "description": "La acequia", "form": "feed",
                "entries": [{"id": "opening", "references": [{"name": "source", "address": uri}]}]}
    value = compact(document)
    commitment = {"length": len(value), "sha256": digest(value)}
    links = [{"name": "r0", "target": {"Address": {"item": item, "schema": schema}}}]
    head = {"item": item, "schema": schema, "revision": 1}
    inline = sign(publisher, "ids/record/2", {
        **head, "content": {"Document": {"definition": None, "links": links, "value": list(value)}},
        "inline": commitment})
    stream = sign(publisher, "ids/record/2", {
        **head, "revision": 2, "content": {"Data": commitment}})
    authority = {"id": network, "seed": [5] * 32}
    ids = {"id": [8] * 16, "seed": [6] * 32}
    assignment = {"collection": collection, "locator": {
        "ids": identity(ids), "access_point": "/run/fixture/ids"}, "revision": 1}
    lookup = {"nonce": [1] * 16, "subject": publisher["id"], "collection": collection}
    resolution = sign(authority, "irs/resolution/1", {
        "request": digest(compact(lookup)), "credential": identity(publisher),
        "credential_revision": 1, "assignment": assignment, "service_revision": 0, "services": []})
    receipt = sign(ids, "ids/accepted/1", {"record": digest(compact(inline)),
                                          "resolution": digest(compact(resolution))})
    window = {"observed": 1000, "expires": 1300, "challenge": [2] * 16}
    route = sign(authority, "irs/public-observation/1", {
        "network": network, "credential": identity(publisher), "revision": 1,
        "assignment": assignment, **window})
    decision = {"network": network, "item": item, "schema": schema, "assignment_revision": 1,
                "sequence": 1, "release": {"pin": {**head, "digest": digest(compact(inline))},
                                            "material": None}, **window}
    proof = {"route": route, "observation": sign(ids, "ids/public-observation/1", decision),
             "accepted": {"record": inline, "lookup": lookup, "resolution": resolution,
                          "receipt": receipt}}
    return {"network": network, "home": uri, "inline": inline, "stream": stream,
            "authority": identity(authority), "proof": proof,
            "credential_key": digest(compact(["directory/public-credential/1", network, publisher["id"]])),
            "edition_key": digest(compact(["directory/public-edition/1", network, item, schema])),
            "digest": digest(compact(inline)), "document": document}


if __name__ == "__main__":
    print(json.dumps(vector(), indent=2))
