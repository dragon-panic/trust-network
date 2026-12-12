"""Compare one manifest dispatch before and after paid deliveries grow archive history."""
import argparse
import json
import os
from pathlib import Path
import statistics
import subprocess

ROOT = Path(__file__).resolve().parents[2]
RELEASE = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")).resolve() / "release"


def measure(work):
    work.mkdir(parents=True, exist_ok=True)
    k = RELEASE / "kerux"
    t = RELEASE / "trust-share"
    v = work / "village"
    edition = work / "edition"
    source = work / "source"
    subprocess.run(["sh", ROOT / "experiments/kerux/kerux-fixture.sh", source], check=True)
    for command in ([t, "init", v], [k, "publish", v, source / "film.m3u8", "History fixture", edition],
                    [k, "admit", v, edition, "reader", "--bytes", "60000000", work / "pass"]):
        subprocess.run(command, check=True, stdout=subprocess.DEVNULL)

    def play(*selection):
        result = subprocess.run([k, "play", "--measure", *selection, edition, work / "pass", work / "receipts",
                                 v / "attachment.json", v / "wallets/reader.json", "--", t, "serve", v, "--measure-archive"],
                                stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
        if result.returncode:
            raise RuntimeError(result.stderr.decode())
        return json.loads(result.stderr)["decisions"]

    def samples():
        return [play("--start", "2", "--count", "1")[0] for _ in range(9)]

    early = samples()
    last = early[-1]["history_events"]
    while last < early[-1]["history_events"] + 250:
        last = play()[-1]["history_events"]
    late = samples()
    if len({(s["blocks"], s["bytes"]) for s in early + late}) != 1:
        raise ValueError("sampled different manifest sizes")
    output = dict(early=early, late=late)
    (work / "history.json").write_text(json.dumps(output, indent=2) + "\n")
    for name, rows in output.items():
        print(name, "events", rows[0]["history_events"], rows[-1]["history_events"],
              "median decision (us)", statistics.median(r["decision_us"] for r in rows))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("work", type=Path, help="new experiment directory")
    measure(parser.parse_args().work.resolve())
