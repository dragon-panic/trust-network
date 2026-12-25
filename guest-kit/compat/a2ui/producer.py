"""Run the shopping vector against an installed tn-app with no profile or services."""
import json
import os
import select
import subprocess
import sys

from check import load, validate_message


def run(program):
    case = load("shopping.json")
    reader, send = os.pipe()
    receive, writer = os.pipe()
    args = [program, "a2ui", "--input", str(reader), "--output", str(writer), "--line"]
    with subprocess.Popen(args, pass_fds=(reader, writer), stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE) as host:
        os.close(reader)
        os.close(writer)
        try:
            with os.fdopen(send, "w", buffering=1) as out, os.fdopen(receive, "rb") as events:
                print(json.dumps(case["initial"]), file=out)
                # These line handles follow the order of focusable controls.
                commands = ["change 0 " + case["edits"]["_01"],
                            "change-json 1 " + json.dumps(case["edits"]["_1"]),
                            "activate 2", "quit", ""]
                host.stdin.write("\n".join(commands).encode())
                host.stdin.flush()
                if not select.select([receive], [], [], 10)[0]:
                    raise TimeoutError("No Add action")
                message = json.loads(events.readline(524289))
                validate_message(message)
                message["action"]["timestamp"] = case["action"]["action"]["timestamp"]
                if message != case["action"]:
                    raise ValueError("Unexpected Add action")
                print(json.dumps(case["updates"]), file=out)
            display = host.communicate(timeout=10)[0].decode()
            if host.returncode or "Added Café" not in display or "Add to list" in display.split("Added Café", 1)[1]:
                raise ValueError("Expected an updated list without the Add button")
            print(display, end="")
        finally:
            host.kill()


if __name__ == "__main__":
    run(sys.argv[1] if len(sys.argv) > 1 else "tn-app")
