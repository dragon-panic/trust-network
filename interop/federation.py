"""Private visit evidence. Independent encodings from disposable wallet seeds."""
from wire import compact, digest, identity, sign


def wallet(number):
    return dict(id=[number] * 16, seed=[number] * 32)


source, destination, sync, group, ids, local, foreign = map(wallet, range(1, 8))
purpose = digest(b"Visiting Students")
mandate = sign(destination, "tn/visit-mandate/1", dict(
    sponsor=identity(source), synchronizer=identity(sync), group=identity(group),
    provider=identity(ids), purpose=purpose, through=2100000000))
application = sign(local, "irs/registration/1", dict(
    network=destination["id"], recovery=identity(destination)))
evidence = []
requests = []
visits = []
for revision, through, withdraw in [(1, 1900000000, False), (2, 1850000000, False), (3, 1850000000, True)]:
    proof = sign(source, "tn/sponsorship/1", dict(
        destination=identity(destination), subject=foreign["id"], purpose=purpose,
        application=digest(compact(application)), revision=revision, through=through, withdraw=withdraw))
    evidence.append(proof)
    requests.append(sign(sync, "tn/synchronize/1", dict(
        mandate=digest(compact(mandate)), evidence=digest(compact(proof)))))
    action = {"Visit": dict(member=local["id"], slot=[8]*16, serial=revision, through=None if withdraw else through)}
    visits.append(sign(group, "tn/group/1", dict(
        network=identity(destination), provider=identity(ids), group=group["id"],
        actor=group["id"], revision=revision, action=action)))
links = [sign(actor, "tn/identity-link/1", dict(
    network=identity(network), peer=identity(peer), counterpart=identity(other),
    purpose=digest(b"private correspondence"), through=1900000000))
    for actor, network, peer, other in [(foreign, source, destination, local),
                                        (local, destination, source, foreign)]]
print(compact(dict(mandate=mandate, application=application, evidence=evidence,
                   requests=requests, visits=visits, links=links)).decode())
