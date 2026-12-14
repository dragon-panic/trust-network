"""Verify a Kerux trial report offline. No process, wallet, key share or event store is opened."""
from collections import Counter
import hashlib
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "interop"))
from wire import compact, digest, verify

HOSTS = ("alice", "bob", "carol")
VIEWERS = ("jo", "reader")


def ref(value):
    return digest(compact(value))


def hexid(value):
    return bytes(value).hex()


def check(test, label):
    if not test:
        raise ValueError(label)


def signed(obj, schema, pin):
    return verify(obj, schema, pin, obj["body"])["body"]


def audit(path):
    def read(name):
        return json.loads((path / name).read_bytes())

    def public(name):
        return read("public/" + name)

    def key(name):
        return public(name + ".json")

    meta = read("run.json")
    payment = key("payment")
    edition = public("edition")
    film = signed(edition, "kerux/vod-webm-av1-opus/2", key("mira"))
    access = public("access")
    offer = signed(access, "kerux/access-offer/1", key("mira"))
    check(offer["edition"] == ref(edition) and meta["edition"] == hexid(ref(edition))
          and offer["root"] == film["root"] and offer["credits"] == 100
          and offer["delegate"] == key("delegate") and offer["custodian"] == payment
          and offer["key_service"] == key("collection") and offer["clearer"] == key("clearer"),
          "membership offer differs from signed edition or service pins")
    check(meta["completed"] == (meta["output_sha256"] == meta["source_sha256"])
          and meta["size"] == film["logical_bytes"], "media result")
    people = (*VIEWERS, "mira", *HOSTS)
    ids = {name:key(name)["id"] for name in people}
    names = {hexid(v):k for k,v in ids.items()}
    accounts = read("accounts.json")
    check(set(accounts)==set(people), "missing participant")
    entries, owners, posted = {}, {}, set()
    available = reserved = issued = 0
    for name, raw in accounts.items():
        account = signed(raw, "payment/participant-statement/1", payment)
        check(account["owner"] == ids[name], "wrong statement recipient")
        check(account["issued"] == (0 if name in HOSTS else 1000000), "opening issue")
        issued += account["issued"]
        balance = account["issued"]
        for line in account["lines"]:
            funds = signed(line["reservation"],"payment/reservation/1",payment)
            order = funds["order"]
            payer, payee = [names[hexid(funds[k]["id"])] for k in ("payer","payee")]
            order_id = hexid(funds["offer"])
            check(payer != payee and name in (payer, payee) and order["production"] == ids[payer]
                  and order["reference"] == funds["offer"][:16] and funds["unit"] == "CooperativeCredit"
                  and funds["custodian"] == payment and funds["clearer"] == key("clearer")
                  and funds["arbiter"] == key("arbiter"), "invalid funding attribution")
            check(entries.setdefault(order_id, line) == line, "counterparties disagree")
            seen = owners.setdefault(order_id, set())
            check(name not in seen, "duplicate reservation")
            seen.add(name)
            check(not line["returned"], "unexpected return in trial")
            if line["posting"]:
                p = signed(line["posting"],"payment/posting/1",payment)
                check(not line["held"] and p["order"] == order and p["payee"] == ids[payee]
                      and p["unit"] == funds["unit"] and p["paid"] == funds["limit"]
                      and p["released"] == 0, "posting differs from reservation")
                balance += p["paid"] if name == payee else -p["paid"]
                if name == payer:
                    posting = hexid(ref(line["posting"]))
                    check(posting not in posted, "duplicate posting reference")
                    posted.add(posting)
            elif name == payer:
                reserved += funds["limit"]
                balance -= funds["limit"]
        check(balance == account["available"], f"unexplained debit or credit for {name}")
        available += balance
    check(all(len(accounts)==2 for accounts in owners.values()) and issued==available+reserved,
          "unmatched account movement")

    unresolved = set(entries)

    def claim(reference, payer, payee, amount):
        r = hexid(reference)
        check(r in unresolved, "missing or reused obligation")
        unresolved.remove(r)
        line = entries[r]
        funding = line["reservation"]["body"]
        check(funding["payer"]["id"]==ids[payer] and funding["payee"]["id"]==ids[payee]
              and funding["limit"]==amount, "unexpected counterparty or tariff")
        return line

    agreements, providers, outcomes = {}, {}, {}
    receipt_ids, copies = [], Counter()
    held = retention = 0
    for host in (*HOSTS,"seed"):
        provider = public(host+".offer")
        providers[host] = provider
        terms = signed(provider,"swarm/provider-offer/1",key(host))
        owner = "jo" if host=="seed" else "mira"
        check(terms["payout"]==key("jo" if host=="seed" else host) and terms["credits_per_kib"]==1,
              "unexpected provider terms")
        agreement = public(host+".agreement")
        agreements[host]=agreement
        contract = signed(agreement,"swarm/retention-agreement/1",key(owner))
        receipt = public(host+".receipt")
        storage = signed(receipt,"swarm/upload-receipt/1",key(host))
        inventory=contract["inventory"]
        data=len(inventory).to_bytes(8,"big")+b"".join(
            bytes(item["address"]) for item in inventory)
        check(contract["root"]==film["root"] and contract["offer"]==ref(provider)
              and storage["agreement"]==ref(agreement) and digest(data)==storage["inventory"]
              and storage["block_count"]==len(inventory) and storage["stored_bytes"]==262144*len(inventory),
              "invalid signed inventory")
        if host=="seed":
            continue
        receipt_ids.append(ref(receipt))
        addresses=[hexid(i["address"]) for i in inventory]
        check(sorted(meta["inventory"][host])==addresses and len(addresses)==len(set(addresses)),
              "redundancy map differs from custody")
        copies.update(addresses)
        obligation=ref(["swarm/retention-installment/1",ref(agreement),0,key("observer")])
        line=claim(obligation,"mira",host,12)
        check(storage["prepayment"]==ref(["swarm/prepayment/1",{"installments":[line["reservation"]]}]),
              "unfunded receipt")
        audit=read(host+".audit")
        finding=signed(audit,"swarm/retention-finding/1",key("observer"))
        challenge=signed(finding["challenge"],"swarm/retention-challenge/1",key("observer"))
        check(finding["receipt"]==ref(receipt) and challenge["agreement"]==ref(agreement)
              and challenge["period"]==0 and contract["start"]<=challenge["issued"]<contract["end"],
              "audit for different agreement or interval")
        disposition=read(host+".settlement")
        outcomes[host]=finding["verdict"]
        if finding["verdict"]=="Passed":
            sample=signed(finding["observation"],"swarm/retention-sample/1",key(host))
            slot=int.from_bytes(bytes(ref(challenge)[:8]),"big")%len(inventory)
            check(sample["present"] and sample["challenge"]==ref(finding["challenge"])
                  and sample["address"]==inventory[slot]["address"] and line["posting"]
                  and disposition["Posted"]==line["posting"], "audit or installment mismatch")
            retention+=12
        else:
            hold=signed(disposition["Held"],"swarm/retention-hold/1",key("clearer"))
            check(line["held"] and not line["posting"] and hold["evidence"]==ref(audit)
                  and hold["reservation"]==ref(line["reservation"])
                  and hold["order"]==line["reservation"]["body"]["order"],"unresolved retention mismatch")
            held+=12
    check(sorted(receipt_ids)==offer["receipts"] and held==reserved,
          "unmatched retention receipts or held balance")
    check(hexid(film["root"]) in meta["pages"] and all(copies[a]==3 for a in meta["pages"])
          and all(copies[a]>=2 for a in meta["data"]) and set(copies)==set(meta["pages"]+meta["data"]),
          "incomplete redundancy")
    if meta["case"].startswith("swarm"):
        check(all(len(v)<len(copies) for v in meta["inventory"].values()), "whole copy in swarm")
    rotated = []
    for host in HOSTS:
        if (path/(host+".permit")).exists():
            permit=signed(read(host+".permit"),"swarm/delivery-grant/1",key(host))
            check(permit["agreement"]==ref(agreements[host]) and permit["root"]==film["root"] and
                  permit["viewer"]["id"]==ids["jo"] and permit["viewer"]!=key("jo"),"permit did not rotate")
            rotated.append(permit["viewer"])
    check(not rotated or all(k==rotated[0] for k in rotated),"different replacement credentials")
    bills = {w:read(w+".bill") for w in VIEWERS}
    delivery, earnings, posted_by_member = {}, [], {}
    repeat_bytes = dispatches = 0
    for who in VIEWERS:
        bill=bills[who]
        check(bill["edition"]==ref(edition),"unrelated bill")
        purchase=claim(ref(["kerux/access/1",ref(access),ids[who]]),who,"mira",100)
        check(purchase["posting"] and bill["membership"]==purchase["posting"], "membership not paid once")
        usage=signed(bill["delivery"],"payment/limit-usage/1",payment)
        lines=signed(bill["lines"],"payment/limit-lines/1",payment)
        limit=usage["limit"]
        check(limit["payer"]==ids[who] and limit["purpose"]==ref(edition) and limit["cap"]==meta["cap"]
              and limit["cap"]==usage["posted"]+usage["reserved"]+usage["unused"]
              and usage["reserved"]==usage["held"]==usage["refunded"]==0
              and lines["usage"]==ref(bill["delivery"]),"screening limit mismatch")
        requests={hexid(r["reservation"]["body"]["offer"]):r for r in lines["orders"]}
        local=read(who+".status")["spending"]
        local_requests={r["request"]:r for r in local["transfers"]}
        check(len(requests)==len(lines["orders"])==len(local["transfers"])
              and set(requests)==set(local_requests),"duplicate charge or unresolved local allocation")
        distinct, sellers, credentials = set(), Counter(), set()
        for evidence in read(who+".evidence"):
            order=evidence["order"]
            viewer=order["request"]["issuer"]
            check(viewer==key(who) or (who=="jo" and viewer in rotated),"unknown historical credential")
            credentials.add(hexid(viewer["key"]))
            request=signed(order["request"],"swarm/block-order/1",viewer)
            quote=request["quote"]
            provider=evidence["provider"]
            host=next(h for h,p in providers.items() if p==provider)
            grant=signed(quote["permit"],"swarm/delivery-grant/1",key(host))
            item=quote["item"]
            dispatch=signed(evidence["dispatch"],"swarm/block-dispatched/1",key(host))
            ack=signed(evidence["ack"],"swarm/block-verified/1",viewer)
            reference=ref(order["request"])
            check(grant["root"]==film["root"] and grant["offer"]==ref(provider) and grant["viewer"]==viewer
                  and grant["agreement"]==ref(agreements[host]) and item in agreements[host]["body"]["inventory"]
                  and dispatch["served"]<grant["until"] and dispatch["request"]==reference
                  and dispatch["reservation"]==ref(order["funds"]) and dispatch["item"]==item==ack["item"]
                  and ack["dispatch"]==ref(evidence["dispatch"]),"unmatched delivery evidence")
            price=item["bytes"]//1024
            line=claim(reference,who,"jo" if host=="seed" else host,price)
            row=local_requests[hexid(reference)]
            check(line==requests.pop(hexid(reference)) and line["reservation"]==order["funds"]
                  and line["reservation"]["body"]["payer"]==viewer
                  and row["address"]==item["address"] and row["fee"]==price
                  and row["posting"]==line["posting"] and row["state"]=="posted","lost or duplicated payment")
            if host=="seed":
                check(who=="reader","unexpected seed buyer")
                earnings.append(line["posting"])
            address=hexid(item["address"])
            if address in distinct:
                repeat_bytes+=item["bytes"]
            distinct.add(address)
            sellers[host]+=price
            dispatches+=1
        check(not requests and sum(sellers.values())==usage["posted"]==local["posted"]==local["allocated"],
              "payment without verified delivery")
        if who=="jo" and meta["completed"]:
            check(distinct==set(copies) and len(credentials)==2, "film coverage or historical signer missing")
            if meta["case"].startswith("swarm"):
                check(len(sellers)>=2,"only one household delivered")
        delivery[who]=dict(sellers)
        posted_by_member[who]=usage["posted"]
    check(not unresolved and repeat_bytes==0 and earnings
          and sorted(map(ref,earnings))==sorted(map(ref,bills["jo"]["lines"]["body"]["earnings"]))
          and not bills["reader"]["lines"]["body"]["earnings"],"unexplained debit or wrong seed payment")
    check(not meta["calls_after_publication"] and not meta["manual_interventions"],"operator intervention")
    if meta["case"].endswith("interrupted"):
        fault=read("fault-status.json")
        pending=[r for r in fault["spending"]["transfers"] if r["state"]=="verified"]
        final=read("jo.status")["spending"]["transfers"]
        check(len(pending)==1 and sum(r["request"]==pending[0]["request"] for r in final)==1,
              "posting retry did not converge")
    exposure=read("exposure.json")
    unpaid=sum(h["dispatches"] for h in exposure.values())-dispatches
    check(unpaid==0 and all(h["outstanding_bytes"]==0 for h in exposure.values()),
          "unmatched dispatch or unacknowledged payload")
    calls=read("calls.json")
    check(not any(c["after_publication"] and c["command"] in
              ("enroll","recognize","fund","permit","issue","advertise","list","offer","index","place","agree")
              for c in calls),"setup operation after publication")
    if meta["paced"]:
        observed=meta["link"]["bytes"]
        check(observed==dispatches*262144,"unmatched payload dispatches")
    return dict(verified=True,balances={n:a["body"]["available"] for n,a in accounts.items()},
                posted_orders=len(posted),membership_credits=200,retention_paid=retention,retention_held=held,
                audits=outcomes,delivery=delivery,posted=posted_by_member,seed_income=delivery["reader"]["seed"],
                repeated_bytes=repeat_bytes,unpaid_dispatches=unpaid,dispatched_blocks=dispatches,
                total_paid=200+sum(posted_by_member.values())+retention,
                committed=200+sum(posted_by_member.values())+retention+held,
                posting_digest=hashlib.sha256(compact(sorted(posted))).hexdigest())


if __name__=="__main__":
    print(json.dumps(audit(Path(sys.argv[1])),indent=2))
