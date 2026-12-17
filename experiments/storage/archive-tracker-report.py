"""Check workload accounting and summarize an IPC observation file or log."""
import json
from pathlib import Path
import sys


def read(path):
    data = path.read_text()
    if data.lstrip().startswith("["):
        return json.loads(data)
    return [json.loads(line[12:]) for line in data.splitlines() if line.startswith("observation ")]


def presentation(row):
    width, double = row["width"], row["double"]
    if width is None:
        return "hash"
    return ("group" if double is None else "double" if double else "single")+str(width)


def summary(rows):
    seeds = {}
    for row in rows:
        key = (row["service"], presentation(row), row["blocks"], row["repetition"])
        if row["route"] == "seed":
            seeds[key] = row
            continue
        operators = row["operators"]
        assert sum(n for name,n in operators.items() if " operator_bytes " in name) == row["wire_bytes"]
        assert sum(n for name,n in operators.items() if name.endswith(" signatures")) == row["signatures"]
        assert not row["duplicate_purchases"]
        if row["warm"] or row["route"] not in ("shared", "separate"):
            continue
        assert row["fills_per_hash"] == row["archives"]
        assert row["origin_bytes"] == row["archives"]*row["blocks"]*4096
        get = lambda suffix: sum(n for name,n in operators.items() if name.endswith(suffix))
        yield dict(service=key[0], format=key[1], blocks=key[2], repetition=key[3],
                   readers=row["readers"], archives=row["archives"],
                   initial=seeds[key]["advertisement_bytes"], lookup_calls=row["lookups"],
                   lookup_window_bytes=row["directory_bytes"], total=row["wire_bytes"],
                   per_read=round(row["wire_bytes"]/row["readers"]), signatures=row["signatures"],
                   stock=get(" stock queries"), busy=get(" tracker busy"), probes=get(" tracker_calls health"),
                   retries=row["failed_readers"], waiting=max(
                       (n for k,n in operators.items() if k.endswith(" peak waiting")),default=0),
                   active=max((n for k,n in operators.items() if k.endswith(" peak active")),default=0),
                   p95_open_us=row.get("p95_open_us"), median_first_us=row["median_first_us"],
                   p95_done_us=row["p95_done_us"])


if __name__ == "__main__":
    source = Path(sys.argv[1]) if len(sys.argv)>1 else Path(__file__).with_name("archive-tracker-measurements.json")
    rows = read(source)
    assert rows
    if "--raw" in sys.argv:
        print("[", ",\n".join(json.dumps(row,separators=(",", ":")) for row in rows), "]", sep="\n")
    else:
        for item in summary(rows):
            print(json.dumps(item))
