"""Disposable signed channel and two author streams, independent of the Rust SDK."""
import ctypes as c

from merkle import leaf, manifest
from wire import N, P, compact, digest, identity, require, sign, sodium


def wallet(n):
    return dict(id=[n] * 16, seed=[n] * 32)


def reference(value):
    return digest(compact(value))


def payload(data):
    return dict(length=len(data), sha256=digest(data))


# Fixed keys and distinct fixed nonces only for reproducing this fixture.
key = bytes(range(32))
topic = bytes(range(32, 64))
encrypt = sodium.crypto_aead_xchacha20poly1305_ietf_encrypt
encrypt.argtypes = [P, P, P, N, P, N, P, P, P]
encrypt.restype = c.c_int


def seal(number, context, data):
    nonce = bytes([number] * 24)
    out = c.create_string_buffer(len(data) + 16)
    aad = compact(context)
    require(encrypt(out, None, data, len(data), aad, len(aad), None, nonce, key) == 0,
            "channel encryption failed")
    return nonce + out.raw


network, control, directory, mira, jo, mira_ids, jo_ids = map(wallet, range(1, 8))
channel = dict(network=identity(network), id=[8] * 16)
classroom = dict(id=[9] * 16, provider=identity(control))
audience = dict(identities=[], groups=[classroom])
definition = sign(network, "tn/channel/1", dict(
    channel=channel, provider=identity(control), revision=1, actor=network["id"],
    title="#water", administrator=mira["id"], moderators=[jo["id"]],
    readers=audience, writers=audience, observers=audience, discovery=identity(directory),
    history="IncludeEarlier", order="AuthorStreams", retention_days=30,
    key=digest(key), topic=digest(topic), status="Active", hidden=[]))

event = "tn/channel-event/1"
collection = reference([event, channel])[:16]


def accepted(author, provider, number, sequence, kind, text, attachment=None):
    operation = [number] * 16
    header = dict(channel=channel, author=author["id"], operation=operation, sequence=sequence,
                  terms=reference(definition), key=digest(key), kind=kind, attachment=attachment)
    ciphertext = seal(number, [event, header], text.encode())
    value = compact(dict(header=header, ciphertext=list(ciphertext)))
    item = dict(collection=dict(subject=author["id"], collection=collection),
                key=reference([event, operation]))
    record = sign(author, "ids/record/2", dict(
        item=item, schema=event, revision=1, content={"Value": list(value)}, inline=payload(value)))
    lookup = dict(nonce=[number + 16] * 16, subject=author["id"], collection=collection)
    locator = dict(ids=identity(provider), access_point=f"/run/fixture/ids-{provider['id'][0]}")
    resolution = sign(network, "irs/resolution/1", dict(
        request=reference(lookup), credential=identity(author), credential_revision=1,
        assignment=dict(collection=collection, locator=locator, revision=1),
        service_revision=0, services=[]))
    receipt = sign(provider, "ids/accepted/1", dict(
        record=reference(record), resolution=reference(resolution)))
    return dict(record=record, lookup=lookup, resolution=resolution, receipt=receipt)


kind = {"Post": dict(work=[10] * 16, revision=1, reply=None)}
attachment = seal(12, ["tn/channel-attachment/1", channel, mira["id"], [13] * 16, kind],
                  b"water\x00\xff")
post = accepted(mira, mira_ids, 13, 1, kind, "Agua en la cocina.", payload(attachment))
pin = dict(author=mira["id"], operation=[13] * 16, digest=reference(post["record"]))
reply = accepted(jo, jo_ids, 14, 1, {"Post": dict(work=[11] * 16, revision=1, reply=pin)},
                 "¿Sigue lloviendo?")
withdrawal = accepted(mira, mira_ids, 15, 2, {"Withdraw": pin}, "")
child = wallet(16)
nest = sign(wallet(9), "tn/group/1", dict(
    network=identity(network), provider=identity(control), group=classroom["id"],
    actor=classroom["id"], revision=1, action={"Nest": dict(group=child["id"], enabled=True)}))
nested = sign(network, "tn/channel/1", dict(
    definition["body"], revision=2, readers=dict(identities=[], groups=[dict(classroom, nested=True)])))

# A short binary probe exercises attribution, graph coverage and key handling.
# The live handoff exercise separately encodes and decodes an actual WebM clip.
archive = wallet(17)
probe = b"\x1a\x45\xdf\xa3binary probe"
private = bytes([18] * 32)
block = leaf(private, bytes([19] * 24), probe)
nodes = {}
root = manifest(nodes, [bytes(digest(block))])
objects = [block, bytes.fromhex(nodes[bytes(root).hex()])]
material = compact(dict(root=root, key=list(private)))
schema = "tn/channel-screening/1"
video_item = dict(collection=dict(subject=jo["id"], collection=digest(schema.encode())[:16]),
                  key=reference([schema, [11] * 16]))
edition = sign(jo, "ids/record/2", dict(
    item=video_item, schema="tn/work/webm/1", revision=1,
    content={"MerkleV1": dict(payload=payload(probe), root=root, previous=None)}))
exact = dict(item=video_item, schema="tn/work/webm/1", revision=1, digest=reference(edition))
consent = sign(jo, schema, dict(
    channel=channel, post=dict(author=jo["id"], operation=[14] * 16, digest=reference(reply["record"])),
    edition=exact, archive=identity(archive), agreement=[20] * 16, through=200, material=digest(material)))
inventory = dict(agreement=[20] * 16, customer=network["id"],
                 blocks=[dict(hash=digest(b), bytes=len(b)) for b in sorted(objects, key=digest)],
                 through=200)
receipt = sign(archive, "archive/inventory/1", dict(
    quote=digest(b"fixture quote"), inventory=inventory, bytes=sum(map(len, objects))))
print(compact(dict(network=identity(network), mira_ids=identity(mira_ids), jo_ids=identity(jo_ids),
                   address=reference(["tn/channel/1", channel]), definition=definition,
                   secrets=dict(key=list(key), topic=list(topic)), post=post, reply=reply,
                   withdrawal=withdrawal, attachment=list(attachment),
                   classroom=identity(wallet(9)), nest=nest, nested=nested,
                   consent=consent, edition=edition, receipt=receipt,
                   material=list(material), objects=list(map(list, objects)))).decode())
