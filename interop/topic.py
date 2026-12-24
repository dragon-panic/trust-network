"""Independent, deterministic directory/1 topic access, source hint and watch page."""
from wire import compact, digest, identity, sign


def wallet(n):
    return dict(id=[n] * 16, seed=[n] * 32)


def reference(value):
    return digest(compact(value))


network = identity(wallet(1))
owner, publisher, observer, provider = map(wallet, [2, 3, 4, 5])
topic = dict(network=network, owner=owner["id"], name=[6] * 32)
access = sign(owner, "directory/topic-access/1", dict(
    topic=topic, provider=identity(provider), actor=observer["id"], revision=1,
    announce=False, observe=True, through=200))
channel, marker = [7] * 32, [8] * 32
topic_key = reference(["directory/topic/1", topic])
binding = reference(["directory/channel/1", topic_key, channel])
hint = sign(publisher, "directory/record/1", dict(
    network=network["id"], key=topic_key, publisher=publisher["id"], id=publisher["id"],
    revision=1, issued=100, expires=200, value=binding + marker))
request = dict(topic=topic, challenge=[9] * 16, mode={"Watch": [10] * 32})
page = sign(provider, "directory/topic-page/1", dict(
    request=reference(["directory/topic-read/1", request]), observer=identity(observer),
    cursor=[11] * 32, more=False, records=[hint]))
print(compact(dict(owner=identity(owner), publisher=identity(publisher),
                   provider=identity(provider), observer=identity(observer),
                   channel=channel, marker=marker, access=access, request=request, page=page)).decode())
