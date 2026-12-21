"""Translate semantic events for the terminal, then compare independent observations."""
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys

here = Path(__file__).resolve().parent
root = here.parent
fixtures = root / "fixtures"
bin_dir = Path(sys.argv[1]).resolve()
bundle = json.loads((here / "cases.json").read_text())
text = bundle["text"]
applications = ["enter", "next", "enter"]
caller = applications + ["next", "next", "next", "enter"]
commands = {
    "editor": applications + ["enter"], "core-editor": applications + ["enter"],
    "caller": caller, "core-caller": caller, "type": ["change 7 " + text],
    "redraw": ["redraw"], "create": ["activate 1", "enter"], "cancel": ["back"],
    "deny-save": ["activate 9", "no"], "save": ["activate 9", "yes"],
    "return": ["activate 10", "yes"], "read": ["activate 5", "yes"],
    "deny-read": ["activate 5", "no"], "switch": ["host", "enter", "next", "enter"],
    "lose": ["activate 9", "yes"], "reconcile": ["host", "previous", "previous", "enter"],
}


def terminal(case):
    args = [bin_dir / "tn-app", "--desktop", "--packages", fixtures, "--line"]
    if not case["events"][0].startswith("core-"):
        args.append("--library")
    if "lose" in case["events"]:
        args.append("--lose-reply")

    def run(events):
        return subprocess.run(args, input="\n".join(events + ["quit", ""]), text=True,
                              capture_output=True, timeout=12, check=True).stdout

    lines = []
    for event in case["events"]:
        if event == "replay":
            frames = re.findall(r"^Frame (\d+) (\d+)$", run(lines), re.M)
            instance, generation = frames[-3]
            lines.append(f"button {instance} {generation} 9")
        else:
            lines.extend(commands[event])
    output = run(lines)
    last = output.rsplit("TN Simulation", 1)[1]
    counts = re.search(r"read=(\d+) write=(\d+) pending=false", last)
    if "--library" in args:
        assert counts, last
    reads, writes = map(int, counts.groups()) if counts else (0, 0)
    if "replay" in case["events"]:
        assert "Expired or invalid control" in last
    if writes:
        assert '"' + text + '"' in output
    if "lose" in case["events"]:
        assert "Indeterminate" in output
    returned = "Reference returned" in output
    if returned:
        service = bundle["service"]
        assert f'Return text {service["first_item"]} revision {service["revision"]}' in output
        assert text not in output.split("Reference returned")[1] or reads == 1
    markers = [("Required feature unavailable", "incompatible"), ("Save confirmed", "recovered"),
               ("Nightingale", "discarded"), ("Denied", "denied"), ("Unavailable", "unavailable"),
               ("Cancelled", "cancelled"), ("Saved", "saved"), ("Text: " + text, "draft"),
               (text, "content")]
    outcome = next((value for marker, value in markers if marker in last), None)
    if not returned and "type" in case["events"] and outcome not in ("discarded", "recovered"):
        assert "Text: " + text in last, last
    return [outcome, writes, reads, returned]


for stem in ["caller", "notes"]:
    data = (fixtures / (stem + ".wasm")).read_bytes()
    assert (fixtures / (stem + ".tnapp")).read_bytes().endswith(data)
    print(stem, hashlib.sha256(data).hexdigest())
other = subprocess.run([bin_dir / "tn-compat", fixtures], input=json.dumps(bundle),
                       check=True, text=True, timeout=15, capture_output=True)
reports = {row["name"]: row["observed"] for row in map(json.loads, other.stdout.splitlines())}
for case in bundle["cases"]:
    observed = terminal(case)
    assert observed == reports[case["name"]] == case["expect"], (case, observed, reports)
    print(case["name"], *observed)
