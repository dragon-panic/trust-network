"""Generate a complete paid Archive delivery with four independent test keys."""
from pathlib import Path
from wire import compact, digest, identity, sign


def reference(record):
    return digest(compact(record))


def vector():
    buyer, seller, clearer, bank = [{"id": [n]*16, "seed": [n]*32} for n in range(1, 5)]
    block = {"hash": digest(bytes([75])*4096), "bytes": 4096}
    terms = {"offer": digest(b"offer"), "payout": identity(seller), "price": 3, "expires": 900}
    quote = sign(seller, "archive/delivery-quote/2",
                 {"block": block, "supply": "Stock", "terms": terms})
    order = sign(buyer, "swarm/block-order/2",
                 {"session": [6]*16, "ceiling": 4, "quote": quote})
    key = {"production": buyer["id"], "reference": reference(order)[:16]}
    funds = sign(bank, "payment/reservation/1", {
        "order": key, "offer": reference(order), "payer": identity(buyer),
        "payee": identity(seller), "clearer": identity(clearer), "arbiter": identity(clearer),
        "custodian": identity(bank), "unit": "CooperativeCredit", "limit": 3, "through": 1200})
    dispatch = sign(seller, "archive/dispatched/1", {
        "buyer": buyer["id"], "order": reference(funds)[:16], "quote": reference(quote),
        "block": block, "served": 810})
    ack = sign(buyer, "swarm/block-verified/1", {
        "dispatch": reference(dispatch), "item": {"address": block["hash"], "bytes": 4096}})
    instruction = sign(clearer, "clearing/post-instruction/1", {
        "order": key, "reservation": reference(funds), "payee": seller["id"],
        "unit": "CooperativeCredit", "amount": 3})
    posting = sign(bank, "payment/posting/1", {
        "instruction": reference(instruction), "order": key, "payee": seller["id"],
        "unit": "CooperativeCredit", "paid": 3, "released": 0})
    return [{"custodian": identity(bank), "clearer": identity(clearer)},
            {"funded": {"request": order, "funds": funds}, "dispatch": dispatch, "ack": ack},
            {"instruction": instruction, "posting": posting}]


if __name__ == "__main__":
    Path(__file__).with_suffix(".json").write_bytes(compact(vector()) + b"\n")
