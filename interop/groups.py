"""Disposable keys for independent group, editor and withdrawal encodings."""
from wire import compact, digest, identity, sign


def wallet(n):
    return dict(id=[n] * 16, seed=[n] * 32)


network, publisher, editors, ids, mira, jo = map(wallet, range(1, 7))
permission = {"Command": "PublishEdition"}
role = sign(mira, "authorization/role/1", dict(
    profile="collection/1", name="Editor", version=1,
    permissions=[permission, {"Subscribe": "EditionPublished"}]))
grant = sign(mira, "authorization/grant/2", dict(
    issuance=[7] * 16, network=identity(network),
    subject={"MembersOf": [editors["id"], "Direct"]}, service=publisher["id"],
    profile="collection/1", scope={"Id": ["Collection", [8] * 16]},
    rights={"Role": role}, through=100))
withdrawal = sign(mira, "authorization/revoke/1", dict(grant=digest(compact(grant))))
changes = []
for actor, action in [
    (editors, {"SetAccess": dict(actor=mira["id"], rights=[{"Command": "Admit"}])}),
    (mira, {"Admit": jo["id"]}),
    (editors, {"Remove": jo["id"]}),
]:
    changes.append(sign(editors, "tn/group/1", dict(
        network=identity(network), provider=identity(ids), group=editors["id"],
        actor=actor["id"], revision=len(changes) + 1, action=action)))
print(compact(dict(network=identity(network), provider=identity(ids), group=identity(editors),
                   owner=identity(mira), changes=changes, grant=grant, withdrawal=withdrawal)).decode())
