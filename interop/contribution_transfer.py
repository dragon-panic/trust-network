"""Synthetic attestations for one compacted log, independent of IDS code."""
from wire import compact, digest, identity, sign


def locator(wallet):
    return dict(ids=identity(wallet), access_point="local")


def handoff():
    source = dict(id=[1]*16, seed=[101]*32)
    destination = dict(id=[2]*16, seed=[102]*32)
    collection = dict(subject=[3]*16, collection=[4]*16)
    placement = dict(collection=collection["collection"], locator=locator(source), revision=5)
    checkpoint = sign(source, "ids-contributions/checkpoint/1",
                      dict(network=[6]*16, collection=collection, source=placement,
                           destination=locator(destination), index=47,
                           state=digest(b"synthetic state")))
    receipt = sign(destination, "ids-contributions/import/1",
                   dict(checkpoint=digest(compact(checkpoint)), verified_index=47))
    return {"checkpoint": checkpoint, "import": receipt}


if __name__ == "__main__":
    print(compact(handoff()).decode())
