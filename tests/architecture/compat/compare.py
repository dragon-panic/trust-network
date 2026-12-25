"""Translate semantic events for the terminal, then compare independent observations."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import shutil
import sys
import tarfile
import tempfile

kit = Path(__file__).resolve().parents[3] / "guest-kit"
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("binaries", type=Path)
parser.add_argument("--subscriptions", action="store_true", help="also run the test-interrupt host's IDS trial")
parser.add_argument("--rebuilt", type=Path, help="directory containing rebuilt Notes and Caller components")
args = parser.parse_args()
bin_dir = args.binaries.resolve()
# Exercise the actual handoff so a missing file cannot be supplied by the checkout.
with tempfile.TemporaryDirectory() as directory:
    archive = Path(directory) / "compat.tar"
    subprocess.run([sys.executable, "-B", Path(__file__).with_name("bundle.py"), archive], check=True)
    with tarfile.open(archive) as package:
        package.extractall(directory, filter="data")
    for script, extra in [("check", []), ("producer", [bin_dir / "tn-app"]), ("consumer", [])]:
        subprocess.run([sys.executable, "-B", f"compat/a2ui/{script}.py", *extra],
                       cwd=directory, check=True)
    bundle = json.loads((Path(directory) / "compat/cases.json").read_bytes())
text = bundle["text"]
applications = ["enter", "next", "enter"]
caller = applications + ["next", "enter"]
commands = {
    "editor": applications + ["enter"], "core-editor": applications + ["enter"],
    "readonly-editor": applications + ["enter"], "resources": ["enter", "enter"],
    "attempt-save": ["activate 9"], "attempt-list": ["activate 1"],
    "caller": caller, "core-caller": caller, "type": ["change 7 " + text],
    "redraw": ["redraw"], "create": ["activate 1", "enter"], "cancel": ["back"],
    "deny-save": ["activate 9", "no"], "save": ["activate 9", "yes"],
    "return": ["activate 10", "yes"], "read": ["activate 5", "yes"],
    "deny-read": ["activate 5", "no"], "switch": ["host", "enter", "next", "enter"],
    "lose": ["activate 9", "yes"], "reconcile": ["host", "previous", "previous", "previous", "enter"],
}


def terminal(case, fixtures, programs, economical=False):
    args = [programs / "tn-app", "--demo", "--packages", fixtures, "--line"]
    if not case["events"][0].startswith("core-"):
        args.append("--library")
    if "lose" in case["events"]:
        args.append("--lose-reply")

    def run(events):
        return subprocess.run(args, input="\n".join(events + ["quit", ""]), text=True,
                              capture_output=True, timeout=12, check=True).stdout

    lines = (["host", "previous", "previous", "enter", "next", "enter", "back", "back"]
             if economical else [])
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
    if "attempt-save" in case["events"] or "attempt-list" in case["events"]:
        assert "Host approval" not in output and "list=0 read=0 write=0" in last, output
        menu = ["host", "next", "next", "enter"]
        if "attempt-save" in case["events"]:
            assert "Denied. Draft retained" in last, last
            guest, operation = "Notes", "CreateText"
        else:
            assert "List my notes" in last, last
            guest, operation = "Resources", "ListItems"
            menu.append("next")
        # The runtime itself refused the proposal before the host could
        # ask for approval. Inspect the same release using trusted controls.
        history = run(lines + menu + ["enter"]).rsplit("Activity - " + guest, 1)[-1]
        assert f"{guest}  {operation}  undeclared, refused before approval" in history, history
        assert f"{operation}  Admitted" not in history and text not in history, history
        if guest == "Notes":
            assert "ReadText  Requested" in history and "ReadText  Admitted" in history, history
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


with tempfile.TemporaryDirectory() as tmp:
    fixtures = Path(tmp)
    originals = kit.parent / "applications/fixtures"
    shutil.copyfile(originals / "sidebar.tnapp", fixtures / "sidebar.tnapp")
    # Keep the existing terminal menu in the text-only cases. Publisher and
    # Reader are exercised separately in the synthetic comparison host.
    headless = fixtures / "headless"
    headless.mkdir()
    for stem in ("caller", "notes", "notes-readonly", "resources-nolist", "publisher", "reader"):
        component = stem.split("-")[0]
        source = args.rebuilt if args.rebuilt and component in ("caller", "notes") else originals
        data = (source / (component + ".wasm")).read_bytes()
        package = (originals / (stem + ".tnapp")).read_bytes()
        offset = 68 + int.from_bytes(package[64:68], "little")
        if package[offset:] != data:
            raise SystemExit(f"{stem} differs from the reviewed component")
        release = headless / (stem + ".tnapp")
        release.write_bytes(package[:offset] + data)
        if stem not in ("publisher", "reader"):
            shutil.copyfile(release, fixtures / release.name)
        print(stem, hashlib.sha256(data).hexdigest())
    other = subprocess.run([bin_dir / "tn-compat", headless], input=json.dumps(bundle),
                           check=True, text=True, timeout=15, stdout=subprocess.PIPE)
    reports = {row["name"]: row["observed"] for row in map(json.loads, other.stdout.splitlines())}
    print("headless feed address", len(reports["feed-address"]), "bytes")
    if args.subscriptions:
        case = bundle["subscription"]
        result = subprocess.run([bin_dir / "tn-app", "test-subscription"],
                                input=json.dumps(case["sessions"]), text=True,
                                capture_output=True, timeout=10, check=True)
        observed = json.loads(result.stdout)
        assert observed == reports["subscription"] == case["expect"], (case, observed, reports)
        print("subscription", observed)
    # The headless host matched the exact declarations and component hashes.
    # Only the disposable installation admits the reduced test packages.
    trial = fixtures / "limited"
    trial.mkdir()
    for filename in ("tn-app", "tn-worker", "admissions.json"):
        shutil.copy(bin_dir / filename, trial)
    shutil.copyfile(originals / "sidebar.tnapp", trial / "sidebar.tnapp")
    for stem, role in [("notes-readonly", "application"), ("resources-nolist", "resources")]:
        release = trial / (stem.split("-")[0] + ".tnapp")
        shutil.copyfile(fixtures / (stem + ".tnapp"), release)
        digest = hashlib.sha256(release.read_bytes()).hexdigest()
        subprocess.run([trial / "tn-app", "releases", "approve", release, digest, role],
                       check=True, timeout=10)
    for case in bundle["cases"]:
        limited = case["events"][0] in ("readonly-editor", "resources")
        source, programs = (trial, trial) if limited else (fixtures, bin_dir)
        observed = terminal(case, source, programs)
        reduced = terminal(case, source, programs, economical=True)
        assert reduced == observed == reports[case["name"]] == case["expect"], (
            case, reduced, observed, reports)
        print(case["name"], *observed)
