"""Fail before running any tests unless the offline IPC contract holds."""
import errno
import os
from pathlib import Path
import socket
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory


def peer(path):
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as client:
        client.connect(path)
        client.sendall(b"hello")
        if client.recv(8) != b"ok":
            raise RuntimeError("missing peer response")


def verify(*, prebuilt=False):
    root = Path("/work/target")
    if Path.cwd() != Path("/work") or Path("/tmp").resolve() != root / "tmp":
        raise RuntimeError("unexpected workspace or temporary directory")
    for hidden in ("/work/.git", "/work/.aws", "/work/.codex", "/run/user", "/home"):
        if Path(hidden).exists():
            raise RuntimeError(f"unexpected host path {hidden}")
    if prebuilt and Path("/registry").exists():
        raise RuntimeError("unexpected Cargo registry in acceptance runtime")
    folders = ["/", "/work", "/work/tests", "/usr", "/dev", "/dev/shm"]
    if not prebuilt:
        folders.append("/registry")
    for folder in folders:
        if not os.statvfs(folder).f_flag & os.ST_RDONLY:
            raise RuntimeError(f"{folder} is writable")
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as denied:
        try:
            denied.bind("/work/outside.sock")
        except OSError as exc:
            if exc.errno != errno.EROFS:
                raise
        else:
            raise RuntimeError("socket bound outside private test output")
    for family in (socket.AF_INET, socket.AF_INET6):
        for kind in (socket.SOCK_STREAM, socket.SOCK_DGRAM):
            try:
                with socket.socket(family, kind):
                    raise RuntimeError(f"unexpected socket access {family}, {kind}")
            except PermissionError as exc:
                if exc.errno != errno.EPERM:
                    raise

    with TemporaryDirectory() as temp:
        if root not in Path(temp).resolve().parents:
            raise RuntimeError("temporary home outside test workspace")
        fifo = Path(temp) / "fifo"
        os.mkfifo(fifo)
        with open(fifo, "r+b", buffering=0) as pipe:
            pipe.write(b"x")
            if pipe.read(1) != b"x":
                raise RuntimeError("FIFO round trip failed")
        with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as server:
            path = temp + "/agent.sock"
            server.bind(path)
            server.listen(1)
            server.settimeout(5)
            with subprocess.Popen([sys.executable, __file__, path]) as child:
                conn, _ = server.accept()
                with conn:
                    conn.settimeout(5)
                    creds = conn.getsockopt(socket.SOL_SOCKET, socket.SO_PEERCRED, 12)
                    pid, uid, _ = struct.unpack("iII", creds)
                    if pid != child.pid or uid != os.geteuid() or not os.path.samefile(
                        f"/proc/{pid}/exe", sys.executable
                    ):
                        raise RuntimeError("could not identify client")
                    if conn.recv(5, socket.MSG_WAITALL) != b"hello":
                        raise RuntimeError("wrong peer message")
                    conn.sendall(b"ok")
                if child.wait(timeout=5):
                    raise RuntimeError("peer failed")
    print("Verified private FIFO and Unix socket peer. IPv4/IPv6 TCP and UDP denied.", flush=True)


if __name__ == "__main__":
    if len(sys.argv) == 2:
        peer(sys.argv[1])
    else:
        verify()
