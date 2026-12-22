"""Relay framed media traffic with a reproducible delay or one missing application message."""
import argparse
import json
from pathlib import Path
import subprocess
import sys
import time


def frame(stream):
    header = stream.read(4)
    if not header:
        return None
    size = int.from_bytes(header, "big")
    if len(header) != 4 or not 0 < size <= 1024 * 1024:
        raise ValueError("invalid frame size")
    body = stream.read(size)
    if len(body) != size:
        raise EOFError("incomplete packet")
    return header + body


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--delay-ms", type=float, default=0)
    parser.add_argument("--drop-role")
    parser.add_argument("--drop-once", type=Path, help="share one dropped reply across parallel relays")
    parser.add_argument("--drop-request", type=int, help="discard this request before the provider receives it")
    parser.add_argument("--drop-reply", type=int, default=1,
                        help="application replies are numbered from one")
    parser.add_argument("attachment", type=Path)
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    roles = json.loads(args.attachment.read_text())["roles"]
    with subprocess.Popen(args.command, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as peer:
        target = None
        index = 0
        try:
            while (request := frame(sys.stdin.buffer)) is not None:
                if index == 0:
                    target = json.loads(request[4:])["body"]["service"]
                selected = args.drop_role is not None and target == roles[args.drop_role]
                if selected and args.drop_request == index:
                    break
                peer.stdin.write(request)
                peer.stdin.flush()
                reply = frame(peer.stdout)
                if reply is None:
                    raise EOFError("provider closed before reply")
                if selected and args.drop_request is None and index == args.drop_reply:
                    if args.drop_once is None:
                        break
                    try:
                        args.drop_once.touch(exist_ok=False)
                        break
                    except FileExistsError:
                        pass
                time.sleep(args.delay_ms / 1000)
                sys.stdout.buffer.write(reply)
                sys.stdout.buffer.flush()
                index += 1
        finally:
            peer.stdin.close()
        return peer.wait()


if __name__ == "__main__":
    sys.exit(main())
