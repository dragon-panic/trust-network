"""Read-only preflight inside an already isolated Linux VM. Never change a link."""
import argparse
from ipaddress import IPv4Interface, IPv4Address, IPv4Network
import json
from pathlib import Path
import subprocess


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def validate(device, address, neighbor, interfaces, routes, selected, forwarding):
    local = IPv4Interface(address)
    peer = IPv4Address(neighbor)
    require(any(local.network.subnet_of(IPv4Network(block)) for block in
                ("10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16")), "expected private IPv4")
    require(local.network.prefixlen == 30 and local.ip in local.network.hosts()
            and peer in local.network.hosts() and peer != local.ip, "expected two /30 neighbors")
    require(forwarding == [0, 0], "kernel forwarding enabled or unknown")
    require({entry["ifname"] for entry in interfaces} == {"lo", device} and device != "lo",
            "use a disconnected guest with just one virtual adapter")
    adapter = next(i for i in interfaces if i["ifname"] == device)
    require({"UP", "LOWER_UP"}.issubset(adapter["flags"]), "no carrier")
    addresses = [a for a in adapter["addr_info"] if a["family"] == "inet"]
    require(len(addresses) == 1 and addresses[0]["local"] == str(local.ip)
            and addresses[0]["prefixlen"] == 30, "wrong primary address")
    require(len(routes) == 1 and routes[0].get("dev") == device
            and routes[0].get("dst") == str(local.network) and "gateway" not in routes[0],
            "unexpected route in guest")
    require(len(selected) == 1 and selected[0].get("prefsrc") == str(local.ip)
            and selected[0].get("dev") == device and "gateway" not in selected[0],
            "wrong egress")
    info = adapter.get("linkinfo", {})
    kind = info.get("info_kind", adapter.get("link_type"))
    if kind == "tun":
        kind = info.get("info_data", {}).get("type", kind)
    return {"owner": "guest", "device": device, "kind": kind, "local": address,
            "peer": neighbor, "route": str(local.network)}


def check(device, address, neighbor):
    def ip(*args):
        return json.loads(subprocess.check_output(["ip", "-j", *args], timeout=5))

    require(not ip("-6", "route", "show", "default"), "unexpected IPv6 default route")
    forwarding = [int(Path("/proc/sys/net", name).read_text())
                  for name in ("ipv4/ip_forward", "ipv6/conf/all/forwarding")]
    return validate(device, address, neighbor, ip("-d", "address", "show"),
                    ip("-4", "route", "show"), ip("-4", "route", "get", str(IPv4Address(neighbor))),
                    forwarding)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("device")
    parser.add_argument("address", help="local IPv4 address including /30")
    parser.add_argument("neighbor", help="peer IPv4 address")
    args = parser.parse_args()
    try:
        print(json.dumps(check(args.device, args.address, args.neighbor)))
    except (ValueError, KeyError, subprocess.SubprocessError, OSError) as e:
        parser.error(str(e))
