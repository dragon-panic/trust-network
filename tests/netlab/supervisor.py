"""Installed supervisor. Only fixed system tools run with lab capabilities."""
from contextlib import contextmanager
from dataclasses import dataclass
import fcntl
import itertools
import json
import os
from pathlib import Path
import select
import signal
import struct
import subprocess
import sys
import time

machine_code, wire_code, mode, requested = sys.argv[1:]
media = requested.split(",")
if requested == "mixed":
    media = ["tap", "veth", "tun"]
elif len(media) == 1:
    media *= 3
if len(media) != 3 or set(media) - {"veth", "tun", "tap"}:
    sys.exit("choose veth, tun, tap, mixed or three comma-separated media")
if mode in ("direct", "quic", "note") and requested not in {"veth", "tun", "tap"}:
    sys.exit("direct uses one link, choose veth, tun or tap")

gtk = mode in ("desktops-gtk", "desktops-gtk-check")
desktop = gtk or mode in ("desktops", "desktops-check")
if desktop and requested != "veth":
    sys.exit("desktops use veth")

started = time.monotonic()
sequence = itertools.count(1)
anchor = os.open("/proc/self/ns/net", os.O_RDONLY)
children = []


def event(kind, **fields):
    print(json.dumps(dict(event=kind, ms=round((time.monotonic() - started) * 1000),
                          **fields)), flush=True)


def require(value, reason):
    if not value:
        raise RuntimeError(reason)


def tool(*args):
    return subprocess.check_output(args, text=True, timeout=5)


def spawn(args, fds):
    child = subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                             bufsize=0, pass_fds=fds)
    children.append(child)
    return child


def response(child):
    require(select.select([child.stdout], [], [], 5)[0], "machine timeout")
    line = child.stdout.readline(4096)
    require(line.endswith(b"\n"), "machine stopped or oversized reply")
    return json.loads(line)


class Machine:
    def __init__(self, name):
        self.name = name
        self.addresses = {}
        # Keep a process in the new namespace so ip can address it by PID.
        os.unshare(os.CLONE_NEWNET)
        try:
            self.net = os.open("/proc/self/ns/net", os.O_RDONLY)
            keeper = subprocess.Popen(["/usr/bin/sleep", "infinity"], stdin=subprocess.DEVNULL)
            children.append(keeper)
            self.pid = str(keeper.pid)
            for key, value in (("ipv4/ip_forward", "0"), ("ipv6/conf/all/forwarding", "0"),
                               ("ipv6/conf/all/disable_ipv6", "1"),
                               ("ipv6/conf/default/disable_ipv6", "1")):
                path = Path("/proc/sys/net", key)
                path.write_text(value + "\n")
                require(path.read_text().strip() == value, "failed sysctl " + key)
            tool("ip", "link", "set", "lo", "up")
        finally:
            os.setns(anchor, os.CLONE_NEWNET)

    @contextmanager
    def enter(self):
        os.setns(self.net, os.CLONE_NEWNET)
        try:
            yield
        finally:
            os.setns(anchor, os.CLONE_NEWNET)

    def start(self):
        with self.enter():
            expected = os.readlink("/proc/self/ns/net")
            devices = {row["ifname"] for row in json.loads(tool("ip", "-j", "link"))}
            require(devices == {"lo", *self.addresses}, "unexpected interface")
            # Each child needs a fresh open file description for its BPF reader.
            bpf = os.open("/proc/self/fd/3", os.O_RDONLY)
            note_files = ["/work/tn", "/work/tn-node", "/work/tn-agent",
                          "/work/note-reader", "/work/note.py"]
            if desktop:
                files = ["/work/" + filename for filename in (
                    "tn", "tn-node", "tn-agent", "tn-app", "tn-worker", "admissions.json",
                    "desktop-link", "desktops.py")]
                files.extend("/work/packages/" + name + ".tnapp" for name in (
                    "sidebar", "shortcuts", "notes", "resources", "publisher", "reader", "gazette", "chat"))
            elif mode in ("screen-a", "screen-b", "screen-exit", "capacity", "race"):
                files = ["/work/screen", "/work/fixture.py"]
            elif mode in ("relay", "console"):
                files = [*note_files, "/work/live-relay"]
            else:
                files = {"quic": ["/trial"], "note": [*note_files, "/work/manifest.json"]}.get(mode, [])
            # Cargo replaces sibling programs while a desktop may be open.
            # Reopening /proc/self/exe after an unlink gives a deleted path,
            # so snapshot the installation into the read-only guest root.
            # Each machine needs its own offsets for --file.
            copies = []
            mounts = []
            try:
                for fd, path in enumerate(files, 4):
                    if desktop and path != "/work/desktop-link":
                        source = os.open(f"/proc/self/fd/{fd}", os.O_RDONLY)
                        copies.append(source)
                        perms = "0500" if os.fstat(fd).st_mode & 0o100 else "0400"
                        mounts.extend(["--perms", perms, "--file", str(source), path])
                    else:
                        mounts.extend(["--ro-bind-fd", str(fd), path])
                self.worker = spawn([
                    "/usr/bin/bwrap", "--unshare-all", "--share-net", "--unshare-user",
                    "--disable-userns", "--die-with-parent", "--new-session", "--cap-drop", "ALL",
                    "--proc", "/proc", "--dev", "/dev", "--remount-ro", "/dev",
                    "--ro-bind", "/usr", "/usr", "--symlink", "usr/bin", "/bin",
                    "--symlink", "usr/lib", "/lib", "--symlink", "usr/lib64", "/lib64",
                    *mounts, "--tmpfs", "/tmp", "--remount-ro", "/", "--chdir", "/tmp", "--clearenv",
                    "--setenv", "HOME", "/tmp", "--setenv", "PATH", "/usr/bin:/bin",
                    "--seccomp", str(bpf), "--", "/usr/bin/python3", "-ISB", "-c",
                    machine_code, self.name, json.dumps(self.addresses), mode
                ], (bpf, *copies, *range(4, 4 + len(files))))
            finally:
                for source in copies:
                    os.close(source)
                os.close(bpf)
        require(response(self.worker) == {"ready": self.name, "network": expected},
                "wrong namespace")
        event("confined", machine=self.name, interfaces=self.addresses)

    def call(self, *args):
        self.worker.stdin.write(json.dumps(args).encode() + b"\n")
        return response(self.worker)


@dataclass
class End:
    machine: Machine
    dev: str
    ip: str

    def configure(self):
        self.machine.addresses[self.dev] = self.ip
        with self.machine.enter():
            tool("ip", "addr", "add", self.ip + "/30", "dev", self.dev)
            tool("ip", "link", "set", self.dev, "up")

    def virtual(self, medium):
        with self.machine.enter():
            fd = os.open("/dev/net/tun", os.O_RDWR | os.O_NONBLOCK)
            # Linux TUNSETIFF, IFF_NO_PI and exclusive creation.
            flags = 0x9000 | {"tun": 1, "tap": 2}[medium]
            result = fcntl.ioctl(fd, 0x400454ca, struct.pack("16sH22x", self.dev.encode(), flags))
            require(result.split(b"\0")[0].decode() == self.dev, "wrong tun device")
            return fd

    def stats(self):
        with self.machine.enter():
            return json.loads(tool("ip", "-j", "-s", "link", "show", "dev", self.dev))[0]

    def carrier(self, up):
        deadline = time.monotonic() + 2
        while ("LOWER_UP" in self.stats()["flags"]) != up:
            require(time.monotonic() < deadline, "carrier timeout " + self.dev)
            time.sleep(0.025)


class Link:
    def __init__(self, label, medium, left, right):
        self.label, self.medium = label, medium
        self.ends = (left, right)
        self.up = True
        self.preset = ["clear", "clear"]
        if medium == "veth":
            tool("ip", "link", "add", left.dev, "netns", left.machine.pid,
                 "type", "veth", "peer", "name", right.dev, "netns", right.machine.pid)
        else:
            a, b = (end.virtual(medium) for end in self.ends)
            self.cable = spawn(["/usr/bin/python3", "-ISB", "-c", wire_code, str(a), str(b)], (a, b))
            os.close(a)
            os.close(b)
        for end in self.ends:
            end.configure()
        for end in self.ends:
            end.carrier(True)
        event("connected", link=label, medium=medium, devices=[left.dev, right.dev])

    def switch(self, up):
        if self.medium == "veth":
            left = self.ends[0]
            with left.machine.enter():
                tool("ip", "link", "set", left.dev, "up" if up else "down")
            for end in self.ends:
                end.carrier(up)
        else:
            cmd = b"1" if up else b"0"
            self.cable.stdin.write(cmd)
            require(select.select([self.cable.stdout], [], [], 2)[0]
                    and self.cable.stdout.read(1) == cmd, "cable control failed")
        self.up = up
        event("link", link=self.label, up=up)

    def shape(self, side, preset):
        end = self.ends[side]
        options = {
            "clear": [],
            "slow": ["delay", "20ms", "2ms", "rate", "40mbit", "seed", "774"],
            "loss": ["delay", "10ms", "loss", "3%", "duplicate", "1%", "reorder", "5%",
                     "seed", "774"],
            "blackhole": ["loss", "100%"],
            "duplicate": ["duplicate", "100%"],
            "100": ["rate", "100mbit", "limit", "2000"],
            "40": ["rate", "40mbit", "limit", "2000"],
        }[preset]
        with end.machine.enter():
            # Changing a netem qdisc in place can retain omitted parameters.
            if self.preset[side] != "clear":
                tool("tc", "qdisc", "del", "dev", end.dev, "root")
            if options:
                tool("tc", "qdisc", "replace", "dev", end.dev, "root", "netem", *options)
            state = tool("tc", "qdisc", "show", "dev", end.dev).strip()
            require(("netem" in state) == bool(options), "unexpected traffic control")
        self.preset[side] = preset
        event("shape", link=self.label, sender=end.machine.name, state=state)

    def mtu(self, size):
        for end in self.ends:
            with end.machine.enter():
                tool("ip", "link", "set", end.dev, "mtu", size)
            require(end.stats()["mtu"] == int(size), "wrong MTU")
        event("mtu", link=self.label, bytes=int(size))

    def probe(self):
        for index, source in enumerate(self.ends):
            dest = self.ends[1 - index]
            blocked = self.preset[index] == "blackhole"
            expected = self.up and not blocked
            number = next(sequence)
            before = [e.stats()["stats64"] for e in (source, dest)]
            sent = source.machine.call("send", source.dev, dest.ip, number, 0)
            received = dest.machine.call("receive", dest.dev, source.ip, number,
                                         1.5 if expected else 0.15)
            after = [e.stats()["stats64"] for e in (source, dest)]
            delta = [after[i][key]["bytes"] - before[i][key]["bytes"]
                     for i, key in enumerate(("tx", "rx"))]
            event("udp", link=self.label, sender=source.machine.name, number=number,
                  sent=sent, received=received, tx_bytes=delta[0], rx_bytes=delta[1])
            if not expected or self.preset[index] != "loss":
                require(received == expected, "unexpected UDP delivery on " + self.label)
            if received:
                require(sent and min(delta) > 0, "missing device counters")
            if blocked and self.up:
                require(sent, "silent loss requires an active sender")


def controls(links):
    print("Commands: check | down A | up A | mtu A 1280|1500 | shape A 0 slow|loss|blackhole|clear | quit",
          flush=True)
    for line in sys.stdin:
        match line.split():
            case ["quit"]:
                return
            case ["check"]:
                for link in links.values():
                    link.probe()
            case [("up" | "down") as state, key] if key in links:
                links[key].switch(state == "up")
            case ["mtu", key, ("1280" | "1500") as size] if key in links:
                links[key].mtu(size)
            case ["shape", key, ("0" | "1") as side, preset] if key in links and preset in (
                    "slow", "loss", "blackhole", "clear"):
                links[key].shape(int(side), preset)
            case _:
                print("unknown control", flush=True)


def output(machine):
    pipe = machine.worker.stdout
    require(select.select([pipe], [], [], 40)[0], "trial timeout " + machine.name)
    line = pipe.readline(32768)
    require(line.endswith(b"\n"), "missing or oversize result from " + machine.name)
    return json.loads(line)


def deliver(machine, record):
    data = json.dumps(record, separators=(",", ":")).encode() + b"\n"
    require(len(data) <= 32768 and machine.worker.stdin.write(data) == len(data), "bad control write")


def trial(direct, laptop, host):
    # Only public setup messages pass through here, before measurement.
    for machine in (laptop, host):
        machine.worker.stdin.write(b"trial\n")
    pins = output(host)
    require(set(pins) == {"certificate", "directory", "calculator", "substitute"}, "invalid public pins")
    deliver(laptop, pins)
    applications = output(laptop)
    require(set(applications) == {"certificate", "mira", "observer"}, "invalid public applications")
    deliver(host, applications)
    require(output(host) == "listening", "host unavailable")
    direct.shape(0, "duplicate")
    before = [end.stats()["stats64"] for end in direct.ends]
    deliver(laptop, "listening")
    result = output(laptop)
    require(set(result) == {"hop_us", "service_us", "query_us", "answer", "saturated_at"}
            and all(type(n) is int and n >= 0 for n in result.values())
            and result["answer"] == 42 and result["saturated_at"] == 8, "wrong calculator result")
    require(output(host) == "one execution", "unexpected calculator executions")
    finished(direct, before, [44443])
    event("calculator", **result, executions=1)


def finished(direct, before, ports):
    for machine in (end.machine for end in direct.ends):
        require(machine.worker.wait(timeout=3) == 0, "workload failed")
    for end, prior in zip(direct.ends, before):
        after = end.stats()["stats64"]
        delta = {direction + "_" + unit: after[direction][unit] - prior[direction][unit]
                 for direction in ("rx", "tx") for unit in ("packets", "bytes")}
        require(min(delta.values()) > 0, "no measured traffic")
        fields = {"port": ports[0]} if len(ports) == 1 else {"ports": ports}
        event("traffic", machine=end.machine.name, device=end.dev, address=end.ip, **fields, **delta)


def artifacts(machine):
    record = output(machine)
    require(set(record) == {"manifest", "script", "tn", "tn-agent", "tn-node", "note-reader"}
            and all(type(value) is str and len(value) == 64
                    and not set(value) - set("0123456789abcdef") for value in record.values()),
            "invalid artifact digests")
    return record


def observations(machine, stage):
    # Never log arbitrary guest messages, credentials or application data.
    operations = {"offer", "grant", "circuits", "lookup", "read", "revision", "signature",
                  "receipt", "content", "monday", "listing", "withdraw", "owner", "live",
                  "fresh", "restart", "enrollment", "resolve", "range", "callback", "write",
                  "administration", "attachment", "storage", "directory"}
    results = {"verified", "allowed", "refused", "directory", "storage", "private", "item",
               "both", "neither", "confirmed", "active", "recovered", "unavailable"}
    record = output(machine)
    require(set(record) == {"stage", "checks"} and record["stage"] == stage, "unexpected note stage")
    checks = record["checks"]
    require(type(checks) is list and 1 <= len(checks) <= 16, "invalid observation count")
    for key, value in checks:
        require(key in operations and (value in results or
                (key == "revision" and type(value) is int and 0 < value < 1000000)),
                "invalid note observation")
    return checks


def note(direct, laptop, host, relay=None, links=None):
    if relay:
        relay.worker.stdin.write(b"trial\n")
    for machine in (laptop, host):
        machine.worker.stdin.write(b"trial\n")
    if not relay:
        digests = artifacts(host)
        require(artifacts(laptop) == digests, "guest builds differ")
        event("artifacts", digests=digests)
    peer = output(laptop)
    require(set(peer) == {"addresses", "certificate"}, "expected reader contact")
    if relay:
        deliver(relay, peer)
        public = output(relay)
        require(set(public) == {"entry", "exit", "control", "reader"}, "bad relay setup")
        deliver(host, public)
        contacts = output(host)
        require(set(contacts) == {"issuer", "body", "signature"}, "bad service pins")
        deliver(relay, contacts)
        require(output(relay) == "listening", "relay unavailable")
    else:
        deliver(host, peer)
    setup = output(host)
    require(set(setup) == {"invitation", "fingerprint", "friday", "monday", "digest", "sample", "range_digest"},
            "expected public invitation and resource addresses")
    measured = [end for link in links.values() for end in link.ends] if relay else direct.ends
    before = [end.stats()["stats64"] for end in measured]
    deliver(laptop, setup)
    actor = output(laptop)
    require(set(actor) == {"reader"} and type(actor["reader"]) is str, "expected reader GUID")
    deliver(host, actor)
    observed = {}
    for stage in ("enrolled", "directory", "storage", "lookup", "granted", "withdrawn", "restart"):
        owner = observations(host, stage)
        if stage == "granted" and mode == "console":
            terminals(links, laptop, host)
        deliver(laptop, stage)
        reader = observations(laptop, stage)
        observed[stage] = dict(reader)
        deliver(host, stage)
        event("checked", stage=stage, owner=owner, reader=reader)
    if relay:
        for machine in (host, laptop):
            require(machine.worker.wait(timeout=5) == 0, "note guest failed")
        deliver(relay, "stop")
        usage = output(relay)
        require(set(usage) == {"bootstrap", "outbound", "return"}
                and all(type(n) is int and n > 0 for n in usage.values()), "bad relay counts")
        require(relay.worker.wait(timeout=3) == 0, "relay failed")
        for end, prior in zip(measured, before):
            after = end.stats()["stats64"]
            delta = {direction + "_" + unit: after[direction][unit] - prior[direction][unit]
                     for direction in ("rx", "tx") for unit in ("packets", "bytes")}
            if end.dev == "alt0":
                require(max(delta.values()) == 0, f"unexpected direct path traffic {delta}")
            else:
                require(min(delta.values()) > 0, "missing relay traffic")
            event("traffic", machine=end.machine.name, device=end.dev, address=end.ip, **delta)
        event("transit", **usage)
    else:
        finished(direct, before, [44443, 44444])
    granted = observed["granted"]
    event("note", friday=granted["read"] == "verified", monday=granted["monday"] == "allowed",
          callback=granted["callback"] == "allowed",
          after_withdrawal=observed["withdrawn"]["live"] == "allowed",
          after_restart=observed["restart"]["fresh"] == "allowed",
          receipt_recovered=observed["restart"]["enrollment"] == "recovered")


def terminals(links, laptop, host):
    print("operator status | operator grants | agent host | agent laptop | reader friday | "
          "reader monday | down A | up A | finish", flush=True)
    for command in sys.stdin:
        match command.split():
            case ["finish"]:
                break
            case ["agent", ("host" | "laptop") as name]:
                target = host if name == "host" else laptop
            case ["reader", ("friday" | "monday")]:
                target = laptop
            case ["operator", ("status" | "grants")]:
                target = host
            case [("up" | "down") as state, key] if key in ("A", "B"):
                links[key].switch(state == "up")
                continue
            case _:
                print("unknown command", flush=True)
                continue
        deliver(target, " ".join(command.split()))
        result = output(target)
        require(type(result) in (str, bool, int), "bad terminal response")
        event("console", machine=target.name, result=result)
    for name in ("A", "B"):
        if not links[name].up:
            links[name].switch(True)
    if links["C"].up:
        links["C"].switch(False)


def snapshot(links):
    return [(link.label, end, end.stats()["stats64"]) for link in links.values() for end in link.ends]


def traffic(before, phase, port):
    for key, end, old in before:
        after = end.stats()["stats64"]
        delta = {direction + "_" + unit: after[direction][unit] - old[direction][unit]
                 for direction in ("rx", "tx") for unit in ("packets", "bytes")}
        require(min(delta.values()) >= 0, "lost counter on " + end.dev)
        event("traffic", phase=phase, link=key, machine=end.machine.name, address=end.ip,
              device=end.dev, port=port, **delta)


def screen(links, laptop, relay, host):
    for guest in (relay, laptop, host):
        guest.worker.stdin.write(b"trial\n")
    neighbors = output(relay)
    require(set(neighbors) == {"west", "east", "offer"}, "bad relay proposal")
    deliver(laptop, neighbors["west"])
    deliver(host, neighbors)
    pins = output(host)
    require(set(pins) == {"roles", "workshop", "alt", "keydesk", "primary", "replacement",
                          "edition", "offer", "decoded"}, "bad public screening pins")
    deliver(laptop, pins)
    application = output(laptop)
    require(set(application) == {"registration", "accepted", "roof", "alt"}, "bad application")
    deliver(host, application)
    beneficiary = output(host)
    deliver(relay, [application["roof"], pins["workshop"], beneficiary])
    contract = output(host)
    require(set(contract) == {"commitment", "manager", "upstream_limit"}, "bad allocation")
    deliver(relay, contract)
    for sender, recipient in ((relay, host), (host, relay), (relay, host)):
        record = output(sender)
        require(set(record) == {"issuer", "body", "signature"}, "bad standing record")
        deliver(recipient, record)
    require(output(host) == "ready", "missing workshop")
    cut = {"screen-a": "A", "screen-b": "B", "screen-exit": "relay"}[mode]
    budget = 0 if cut == "relay" else 40000000
    event("screening", cut=cut, port=44446)
    before = snapshot(links)
    deliver(laptop, "start")
    checkpoint = output(laptop)
    require(set(checkpoint) == {"hop_us", "service_us", "first_us", "blocks", "output", "peak_kib", "calls"}
            and checkpoint["blocks"] == 2 and min(checkpoint.values()) > 0, "no verified prefix")
    event("checkpoint", **checkpoint)
    traffic(before, "primary", 44446)
    links["C"].switch(True)

    def authorize():
        deliver(host, "authorize")
        require(output(host) == "authorized", "missing reservation")
        event("reserved", bytes=8000000, nanocents=budget, over_budget_refused=True)

    def terminate_relay():
        deliver(relay, "withdraw")
        receipt = output(relay)
        require(set(receipt) == {"issuer", "body", "signature"}, "bad relay receipt")
        summary = output(relay)
        require(set(summary) == {"peak_kib", "peak_frame", "bindings", "circuits"}
                and 0 < summary["peak_frame"] <= 16384, "bad relay resources")
        require(relay.worker.wait(timeout=4) == 0, "relay did not exit")
        event("withdrawn", accepted=receipt["body"]["bytes"], **summary)
        return receipt

    if cut == "B":
        authorize()
    if cut == "relay":
        receipt = terminate_relay()
        require(all(end.stats()["flags"].count("LOWER_UP")
                    for key in ("A", "B") for end in links[key].ends), "unexpected cable failure")
    else:
        links[cut].switch(False)
        # Test a disappearing interface on the disposable veth pair. Both
        # namespace ends belong to this lab. No external devices are removed.
        if cut == "A" and links[cut].medium == "veth":
            with laptop.enter():
                tool("ip", "link", "delete", "dev", "roof0")
            for end in links[cut].ends:
                with end.machine.enter():
                    require(end.dev not in [i["ifname"] for i in json.loads(tool("ip", "-j", "link"))],
                            "veth pair still present")
            event("removed", link="A", devices=["roof0", "west0"])
            links = {key: link for key, link in links.items() if key != "A"}
    before = snapshot(links)
    deliver(laptop, "cut")
    require(output(laptop) == "paused", "expected interruption")
    event("paused", authorized=cut == "B")
    traffic(before, "paused", 44446)
    if cut != "relay":
        receipt = terminate_relay()
    if cut != "B":
        authorize()
    before = snapshot(links)
    deliver(laptop, "resume")
    result = output(laptop)
    require(set(result) == {"blocks", "verified", "resumed_segments", "interrupted_us", "next_us",
                             "dispatch_recovered", "audio", "video", "calls", "peak_kib"} and all(result.values()),
            "invalid resume result")
    event("resumed", **result)
    traffic(before, "fallback", 44446)
    deliver(host, receipt)
    bill = output(host)
    require(set(bill) == {"accepted", "nanocents", "held", "available", "price"}
            and bill["nanocents"] == bill["accepted"] * bill["price"]
            and bill["held"] == 0 and bill["available"] + bill["nanocents"] == budget,
            "unreconciled carriage")
    event("bill", **bill)
    require(output(host) == "replacement", "missing replacement")
    before = snapshot(links)
    deliver(laptop, "replacement")
    comparison = output(laptop)
    require(set(comparison) == {"blocks", "segments", "same_output", "first_us", "hop_us", "service_us",
                                "calls", "peak_kib"}
            and comparison["same_output"], "edition differs")
    deliver(host, "decoded")
    require(output(host) == "complete", "screening failed")
    for guest in (host, laptop):
        require(guest.worker.wait(timeout=4) == 0, "screening guest failed")
    traffic(before, "replacement", 44446)
    event("replacement", **comparison)


def capacity(west, laptop, relay):
    for guest in (laptop, relay):
        guest.worker.stdin.write(b"trial\n")
    deliver(laptop, output(relay))
    for rate, priority in (("100", False), ("100", True), ("40", True)):
        west.shape(1, rate)
        deliver(laptop, [int(rate), priority])
        require(output(laptop) == "listening", "missing workloads")
        before = snapshot({"A": west})
        deliver(relay, [int(rate), priority])
        sent = output(relay)
        require(set(sent) == {"issuer", "body", "signature"}, "missing signed measurements")
        deliver(laptop, sent)
        result = output(laptop)
        require(set(result) == {"sent", "received", "verified", "player", "stalls", "seconds",
                                "oldest_ms", "misses", "samples", "peak_queue"},
                "bad capacity result")
        event("capacity", rate=int(rate), priority=priority, **result)
        traffic(before, "priority" if priority else "equal", 44448)
    west.shape(1, "clear")
    for guest in (laptop, relay):
        require(guest.worker.wait(timeout=5) == 0, "workload failed")


def race(links, laptop, second, host):
    for guest in (laptop, second, host):
        guest.worker.stdin.write(b"trial\n")
    deliver(host, [output(laptop), output(second)])
    pins = output(host)
    require(len(pins) == 2, "expected two buyer contacts")
    before = snapshot(links)
    for guest, contact in zip((laptop, second), pins):
        deliver(guest, contact)
    outcomes = [output(guest) for guest in (laptop, second)]
    require(sorted(outcomes) == ["committed", "refused"], "expected one purchase")
    deliver(host, "reconcile")
    report = output(host)
    require(set(report) == {"available", "charged", "pending", "additional_bytes", "buyers"},
            "bad reconciliation")
    for guest in (laptop, second, host):
        require(guest.worker.wait(timeout=5) == 0, "buyer race failed")
    traffic(before, "race", 44447)
    event("race", **report)


def desktops(links, mira, jo, lee):
    import base64

    seats = {"Mira": mira, "Jo": jo, "Lee": lee}
    for seat in seats.values():
        seat.worker.stdin.write(b"trial\n")
    public = output(mira)
    contacts = {}
    for name, remote in (("Jo", jo), ("Lee", lee)):
        contacts.update(output(remote))
        deliver(remote, {name: public[name]})
    deliver(mira, contacts)
    invitation = output(mira)
    for remote in (jo, lee):
        deliver(remote, invitation)
    people = {name: output(seat) for name, seat in seats.items()}
    for key in ("subject", "home", "reading"):
        require(len({p[key] for p in people.values()}) == 3, "reused " + key)
    authors = [p["subject"] for p in people.values()]
    deliver(mira, {"authors": authors})
    channel = output(mira)
    for remote in (jo, lee):
        deliver(remote, {"authors": authors, "channel": channel})
        require(output(remote) == channel, "wrong private channel")
    for seat in seats.values():
        deliver(seat, "seal")
        require(output(seat) == "sealed", "unfinished enrollment")

    if mode == "desktops-gtk-check":
        # The confined test drivers handle the private window frames. Pass
        # only the address that Publisher returned in response to Copy.
        before = snapshot(links)
        deliver(mira, {"check-window": None})
        copied = output(mira)
        require(copied == people["Mira"]["home"], "wrong feed address")
        deliver(jo, {"check-window": copied})
        require(output(jo) == "read", "Reader did not display Mira's post")
        deliver(lee, {"check-window": None})
        require(output(lee) == "reopened", "Notes did not reopen Lee's work")
        traffic(before, "windows", 44443)
        event("ready", renderer="gtk", publications=1, reads=1, notes=1, desktops=3)
        return

    if mode == "desktops-check":
        before = snapshot(links)
        for name, seat in seats.items():
            deliver(seat, "publish")
            copied = output(seat)
            require(copied == people[name]["home"], "wrong feed address")
            for reader, remote in seats.items():
                if remote is not seat:
                    deliver(remote, [name, copied])
                    require(output(remote) == "ok", "reading failed")
                    event("read", author=name, reader=reader)
        for key, end, old in before:
            stats = end.stats()["stats64"]
            for direction in ("rx", "tx"):
                active = stats[direction]["bytes"] > old[direction]["bytes"]
                require(active == (key != "C"), "unexpected desktop path")
        traffic(before, "editions", 44443)
        before = snapshot(links)
        for seat, action in [(mira, "post"), (jo, "reply"), (lee, "catch-up"), (mira, "resume")]:
            deliver(seat, {"private": action})
            report = output(seat)
            require(report.get("action") == action, "channel check failed")
            event("channel", **report)
        traffic(before, "channel", 44443)

    for seat in seats.values():
        deliver(seat, "window" if gtk else "terminal")
    if mode == "desktops-check":
        def frame(seat, text, keys=None, rows=32):
            if keys:
                deliver(seat, ["input", base64.b64encode(keys).decode()])
            data = b""
            end = f"\033[{rows};1H".encode()
            while b"\033[K\033[0m" not in data.partition(end)[2]:
                data += base64.b64decode(output(seat), validate=True)
                require(len(data) < 131072, "oversize desktop frame")
            require(text in data and b"unavailable" not in data, f"missing {text!r}: {data[:2300]!r}")
            return data

        copied_links = {}
        for name, seat in seats.items():
            frame(seat, b"Publisher", rows=30)
            deliver(seat, ["resize", 32, 64])
            frame(seat, b"Publisher")
            frame(seat, b"Post publicly to Personal feed", b"\r")
            frame(seat, b"> [ Post publicly to Personal feed ]", b"\t")
            frame(seat, b"> [ Show my feed link ]", b"\t")
            frame(seat, b"Show your permanent feed link", b"\r")
            shown = frame(seat, b"Feed link", b"y")
            prefix = b"\033]52;c;"
            require(prefix not in shown, "display copied a link without a request")
            copied = frame(seat, prefix, b"\x19")
            copied_links[name] = base64.b64decode(copied.split(prefix)[1].split(b"\x07")[0], validate=True)
            require(copied_links[name] == people[name]["home"].encode(), "wrong clipboard bytes")

        for (name, seat), author in zip(seats.items(), ("Lee", "Mira", "Jo")):
            frame(seat, b"Publisher", b"\033OQ")
            frame(seat, b"> Reader", b"\t")
            frame(seat, b"Address", b"\r")
            frame(seat, b"Address", b"\x15")
            # Retain coverage of the lab's exact edition shortcut.
            frame(seat, b"| ...", b"\x07")
            frame(seat, b"Address", b"\x15")
            edited = frame(seat, b"| ...", b"\033[200~" + copied_links[author] + b"\033[201~")
            require(b"Host approval" not in edited, "paste activated a request")
            frame(seat, copied_links[author][:10], b"\t")
            frame(seat, b"Host approval", b"\r")
            frame(seat, b"Public sequence", b"y")
            event("terminal", name=name, opened="Reader", copied_from=author, paste=True)
        event("ready", publications=3, reads=6, desktops=3)
        return

    event("desktops", people=people, **({"renderer": "gtk"} if gtk else {}))
    pipes = {seat.worker.stdout: name for name, seat in seats.items()}
    # Names in this table cannot send input or receive frames. The machine
    # acknowledges only after retiring its previous host and both pipes.
    stopping = {}
    pending = b""
    while True:
        for source in select.select([0, *pipes], [], [])[0]:
            if source != 0:
                name = pipes[source]
                data = output(seats[name])
                if name in stopping and data == [stopping[name]]:
                    event(stopping.pop(name), name=name)
                    if data == ["closed"]:
                        del pipes[source]
                else:
                    require(isinstance(data, str) and len(data) <= 8192, "invalid frame")
                    if name not in stopping:
                        event("output", name=name, data=data)
                continue
            data = os.read(0, 16384)
            if not data:
                return
            *lines, pending = (pending + data).split(b"\n")
            require(len(pending) <= 8192, "oversized desktop input")
            for line in lines:
                match json.loads(line):
                    case ["quit"]:
                        return
                    case ["resize", name, int(rows), int(cols)] if not gtk and 0 < rows <= 65535 and 0 < cols <= 65535:
                        deliver(seats[name], ["resize", rows, cols])
                    case [("restart" | "close") as action, name] if gtk and name in pipes.values():
                        require(name not in stopping, "desktop already stopping")
                        stopping[name] = "restarted" if action == "restart" else "closed"
                        deliver(seats[name], [action])
                    case ["input", name, str(keys)] if len(keys) <= 4096:
                        if name not in stopping and name in pipes.values():
                            deliver(seats[name], ["input", keys])
                    case _:
                        raise ValueError("bad desktop command")


def main():
    require(os.getpid() == 1, "missing private PID namespace")
    require(os.fstat(3).st_size > 0, "missing socket filter")
    require([d["ifname"] for d in json.loads(tool("ip", "-j", "link"))] == ["lo"],
            "expected an empty supervisor network")
    event("topology", requested=requested)
    if mode in ("direct", "quic", "note"):
        laptop, host = Machine("laptop"), Machine("host")
        direct = Link("C", media[2], End(laptop, "alt0", "10.77.3.1"), End(host, "alt0", "10.77.3.2"))
        laptop.start()
        host.start()
        direct.probe()
        direct.switch(False)
        direct.probe()
        direct.switch(True)
        direct.mtu("1280")
        direct.probe()
        direct.mtu("1500")
        event("ready", media=[media[2]], direct=True)
        if mode == "quic":
            trial(direct, laptop, host)
        elif mode == "note":
            note(direct, laptop, host)
        return
    laptop, relay, host = machines = [Machine(role) for role in ("laptop", "relay", "host")]
    links = {
        "A": Link("A", media[0], End(laptop, "roof0", "10.77.1.1"), End(relay, "west0", "10.77.1.2")),
        "B": Link("B", media[1], End(relay, "east0", "10.77.2.1"), End(host, "line0", "10.77.2.2")),
        "C": Link("C", media[2], End(laptop, "alt0", "10.77.3.1"), End(host, "alt0", "10.77.3.2")),
    }
    if desktop:
        for machine in machines:
            machine.start()
        for link in links.values():
            link.probe()
        links["C"].switch(False)
        desktops(links, relay, laptop, host)
        return
    if mode == "race":
        second = Machine("second")
        machines.append(second)
        links["A2"] = Link("A2", media[0], End(second, "roof0", "10.77.4.1"),
                           End(relay, "west1", "10.77.4.2"))
        links["C2"] = Link("C2", media[2], End(second, "alt0", "10.77.5.1"),
                           End(host, "alt1", "10.77.5.2"))
    for machine in machines:
        machine.start()
    for link in links.values():
        link.probe()
    for cut in links.values():
        cut.switch(False)
        for link in links.values():
            link.probe()
        cut.switch(True)
        cut.probe()
    links["A"].shape(0, "blackhole")
    links["A"].probe()
    links["A"].shape(0, "clear")
    links["A"].probe()
    links["C"].switch(False)
    if mode in ("relay", "console"):
        # A dropped TAP cable still accepts local transmissions, including
        # neighbor discovery after the preflight. Quiesce both interfaces.
        for end in links["C"].ends:
            with end.machine.enter():
                tool("ip", "link", "set", "dev", end.dev, "down")
            require("UP" not in end.stats()["flags"], "direct interface still up")
    event("ready", media=media, fallback=False)
    if mode == "lab":
        controls(links)
    elif mode in ("relay", "console"):
        note(None, laptop, host, relay, links)
    elif mode in ("screen-a", "screen-b", "screen-exit"):
        screen(links, laptop, relay, host)
    elif mode == "capacity":
        capacity(links["A"], laptop, relay)
    elif mode == "race":
        links["C"].switch(True)
        race(links, laptop, second, host)


signal.signal(signal.SIGTERM, lambda *_: sys.exit(1))
if mode in ("quic", "note", "relay", "desktops-check", "desktops-gtk-check", "screen-a", "screen-b",
            "screen-exit", "capacity", "race"):
    signal.signal(signal.SIGALRM, lambda *_: sys.exit("trial timeout"))
    signal.alarm(60 if mode == "quic" else 120)
try:
    main()
finally:
    for child in reversed(children):
        child.terminate()
    for child in children:
        child.wait(timeout=3)
