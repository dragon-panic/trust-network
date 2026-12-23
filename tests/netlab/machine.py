"""Run inside the machine sandbox. Use one bound UDP socket per interface."""
import errno
import ipaddress
import json
import os
from pathlib import Path
import socket
import struct
import sys
import time

port = 44440
name = sys.argv[1]
interfaces = json.loads(sys.argv[2])


def verify():
    status = dict(line.split(":", 1) for line in Path("/proc/self/status").read_text().splitlines())
    if any(int(status[key], 16) for key in ("CapEff", "CapAmb", "CapBnd", "CapPrm")):
        raise RuntimeError("unexpected capabilities")
    if int(status["NoNewPrivs"]) != 1 or int(status["Seccomp"]) != 2:
        raise RuntimeError("missing process restrictions")
    for path in ("/dev/net/tun", "/home", "/run", "/sys", "/work/.git"):
        if os.path.exists(path):
            raise RuntimeError("unexpected mount " + path)
    for path in ("/", "/usr", "/dev", "/dev/shm"):
        if not os.statvfs(path).f_flag & os.ST_RDONLY:
            raise RuntimeError("unexpected writable path " + path)
    for spec in ((socket.AF_INET, socket.SOCK_STREAM), (socket.AF_INET6, socket.SOCK_DGRAM),
                 (socket.AF_NETLINK, socket.SOCK_RAW), (socket.AF_INET, socket.SOCK_RAW, 1)):
        try:
            with socket.socket(*spec):
                raise RuntimeError("unexpected socket access")
        except PermissionError:
            pass
    for path in ("ipv4/ip_forward", "ipv6/conf/all/forwarding"):
        if Path("/proc/sys/net", path).read_text().strip() != "0":
            raise RuntimeError("kernel forwarding enabled")
    routes = Path("/proc/net/route").read_text().splitlines()[1:]
    if any(row.split()[1] == "00000000" for row in routes):
        raise RuntimeError("unexpected default route")
    attached = {ipaddress.ip_network(ip + "/30", strict=False) for ip in interfaces.values()}
    for n in (1, 2, 3, 4, 5):
        remote = ipaddress.ip_address(f"10.77.{n}.1")
        if any(remote in subnet for subnet in attached):
            continue
        with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as probe:
            try:
                probe.connect((str(remote), port))
            except OSError as error:
                if error.errno != errno.ENETUNREACH:
                    raise
            else:
                raise RuntimeError("unexpected route to non-neighbor")
    # All three machines must independently bind this same Unix socket path.
    local = socket.socket(socket.AF_UNIX)
    local.bind("/tmp/local.sock")
    local.listen()
    for path in ("/trial", "/work/tn", "/work/tn-node", "/work/tn-agent",
                 "/work/note-reader", "/work/note.py", "/work/manifest.json", "/work/live-relay",
                 "/work/screen", "/work/fixture.py"):
        if os.path.exists(path) and not os.statvfs(path).f_flag & os.ST_RDONLY:
            raise RuntimeError("writable workload " + path)
    if os.path.exists("/work/desktops.py"):
        for path in ("tn", "tn-node", "tn-agent", "tn-app", "tn-worker", "admissions.json",
                     "packages/publisher.tnapp"):
            file = Path("/work", path)
            if file.stat().st_dev != os.stat("/").st_dev or file.is_mount():
                raise RuntimeError("expected private installation copy " + path)
    return local


def serve():
    local = verify()
    ports = {}
    for device, address in interfaces.items():
        sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        sock.setsockopt(socket.IPPROTO_IP, socket.IP_PKTINFO, 1)
        sock.bind((address, port))
        ports[device] = sock
    print(json.dumps({"ready": name, "network": os.readlink("/proc/self/ns/net")}), flush=True)
    for line in sys.stdin:
        if line == "trial\n":
            # The probe has checked confinement and the supervisor has finished
            # its physical path tests. No probe descriptors survive exec.
            local.close()
            for bound in ports.values():
                bound.close()
            if os.path.exists("/work/desktops.py"):
                os.execve("/usr/bin/python3",
                          ["/usr/bin/python3", "-ISB", "/work/desktops.py", name], os.environ)
            if os.path.exists("/work/screen"):
                os.execve("/work/screen", ["/work/screen", name, sys.argv[3]], os.environ)
            if name == "relay" and os.path.exists("/work/live-relay"):
                os.execve("/work/live-relay", ["/work/live-relay"], os.environ)
            if os.path.exists("/work/note.py"):
                os.execve("/usr/bin/python3",
                          ["/usr/bin/python3", "-ISB", "/work/note.py", name], os.environ)
            os.execve("/trial", ["/trial", name], os.environ)
        command, device, address, number, wait = json.loads(line)
        sock = ports[device]
        data = struct.pack("!Q", number)
        peer = (address, port)
        if command == "send":
            try:
                ok = sock.sendto(data, peer) == len(data)
            except OSError as e:
                if e.errno not in (errno.ENETUNREACH, errno.ENETDOWN, errno.EHOSTUNREACH):
                    raise
                ok = False
        elif command == "receive":
            deadline = time.monotonic() + wait
            ok = False
            while time.monotonic() < deadline:
                sock.settimeout(max(0.001, deadline - time.monotonic()))
                try:
                    packet, ancillary, flags, source = sock.recvmsg(128, 128)
                except TimeoutError:
                    break
                if packet != data:
                    continue
                if flags or source != peer:
                    raise RuntimeError("wrong source or truncated probe")
                for level, kind, value in ancillary:
                    if (level, kind) == (socket.IPPROTO_IP, socket.IP_PKTINFO):
                        index, _, dst = struct.unpack("=I4s4s", value)
                        if index != socket.if_nametoindex(device) or socket.inet_ntoa(dst) != interfaces[device]:
                            raise RuntimeError("probe took an unexpected path")
                        ok = True
                if not ok:
                    raise RuntimeError("missing ingress information")
                break
        else:
            raise RuntimeError("invalid probe")
        print(json.dumps(ok), flush=True)
    local.close()


serve()
