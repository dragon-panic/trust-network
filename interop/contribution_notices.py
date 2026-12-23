"""Signed IDS notices for a reader following one stream after retirement."""
from wire import compact, digest, identity, sign


def notices():
    provider = dict(id=[1] * 16, seed=[101] * 32)
    collection = dict(subject=[2] * 16, collection=[3] * 16)
    route = dict(network=[4] * 16, collection=collection,
                 provider=identity(provider), assignment=1)
    rows = []
    after = None
    # Only the IDS interprets cursors. Use opaque examples and synthetic batch
    # digests to cover the initial cutoff, two pages and an unchanged poll.
    for position, more, batches in [
        (0, False, []),
        (1, True, [digest(b"first visible batch")]),
        (2, False, [digest(b"second visible batch")]),
        (2, False, []),
    ]:
        request = {"Notices": dict(route=route, stream=[5] * 16, after=after, limit=1)}
        through = digest(bytes([position]))
        body = dict(retired=True, request=digest(compact(["ids-contributions/1", request])),
                    through=through, more=more, digests=batches)
        reply = {"Notices": sign(provider, "ids-contributions/notices/1", body)}
        rows.append([request, reply])
        after = through
    return rows


if __name__ == "__main__":
    print(compact(notices()).decode())
