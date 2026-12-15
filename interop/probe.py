"""Start a new circuit for each wallet and verify a block against its address."""
import argparse
import json

from control import Client, Denied, load
from wire import digest, guid


def probe(route, wallet):
    root = route["retention"]["body"]["inventory"]["blocks"][0]["hash"]
    try:
        with Client(route, wallet) as client:
            block,_ = client.fetch(wallet,client.quote(root),guid())
    except Denied:
        return "denied"
    return "verified" if digest(bytes(block)) == root else "incorrect bytes"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("route")
    parser.add_argument("wallet", nargs="+")
    args = parser.parse_args()
    print(json.dumps([probe(load(args.route), load(wallet)) for wallet in args.wallet]))
