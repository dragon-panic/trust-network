"""Print median measurements for each initial placement and workload."""

import json
import statistics
import sys
from pathlib import Path


def summarize(path):
    trials = json.loads(path.read_text())
    print("| Work | Hosts | Lookups | Admissions | Framed B | Package B | Journal B | ms |")
    print("| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |")
    for key, task in (("workload", "Two sources"), ("player", "Player"), ("handoff", "Move")):
        for count in (1, 2):
            rows = [t[key] for t in trials if t["providers"] == count]
            for row in rows:
                row["framed"] = row["directory_bytes"] + row["ids_bytes"]
            columns = ("private_lookups", "admissions", "framed", "package_bytes", "journal_bytes")
            values = [statistics.median(row[k] for row in rows) for k in columns]
            ms = statistics.median(row["elapsed_us"] for row in rows) / 1000
            cells = [task, str(count), *(f"{v:,}" for v in values), f"{ms:.3f}"]
            print("| " + " | ".join(cells) + " |")


if __name__ == "__main__":
    summarize(Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).with_name("collection-costs.json"))
