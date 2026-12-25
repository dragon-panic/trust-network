"""Summarize a complete pair of local GTK logs without exporting the input traces."""
from collections import Counter
import csv
import json
from math import isfinite
from pathlib import Path
import statistics
import sys


def summarize(log):
    rows = log["recent"]
    reviews = log.get("reviews", [])
    if len(reviews) > 256 or len(reviews) != log.get("review_count", 0):
        raise ValueError("incomplete review log")
    if not rows and not reviews:
        raise ValueError("no drawing inputs or review decisions")
    if len(rows) > 256 or len(rows) != log["inputs"] or any(
            row["input"] != i for i, row in enumerate(rows, 1)):
        raise ValueError("expected a complete trial of up to 256 drawing inputs")
    times = []
    actions = {}
    viewports = Counter()
    for row in rows:
        action, outcome = row["action"], row["outcome"]
        if action not in ("pan", "pointer", "choose", "pause") or outcome not in (
                "after-paint", "replaced", "unchanged", "no frame", "hidden", "closed"):
            raise ValueError("unknown input or outcome")
        if outcome == "after-paint":
            ms = row["gtk_after_paint_ms"]
            if not isfinite(ms) or ms < 0:
                raise ValueError("invalid GTK time")
            times.append(ms)
        actions.setdefault(action, Counter())[outcome] += 1
        width, height = row["viewport"]
        viewports[f"{width}x{height}"] += 1
    report = dict(inputs=len(rows), viewport_counts=viewports, actions=actions,
                  gtk_after_paint_ms=dict(samples=len(times),
                                          median=statistics.median(times) if times else None,
                                          maximum=max(times, default=None)))
    if "reviews" in log:
        decisions = {}
        for review in reviews:
            decision = review["decision"]
            if decision not in ("keep", "cancel") or not 0 <= review["after_input"] <= len(rows):
                raise ValueError("invalid review")
            counts = decisions.setdefault(decision, dict(total=0, entered_cancel=0, returned_save=0))
            counts["total"] += 1
            counts["entered_cancel"] += review["entered"] == "cancel"
            counts["returned_save"] += review["returned"] == "save"
        report["review_focus"] = decisions
    return report


def camera_times(logs, stream):
    """Pair human annotations with drawing inputs, independently of GTK timings."""
    reader = csv.reader(stream)
    if next(reader, None) != ["window", "input", "observation", "fps", "press", "change"]:
        raise ValueError("expected camera.csv header from physical-display.md")
    seen = set()
    for name, number, observation, rate, press, change in reader:
        index = int(number)
        if name not in logs or not 1 <= index <= len(logs[name]["recent"]) or (name, index) in seen:
            raise ValueError("unknown or repeated camera input")
        seen.add((name, index))
        row = logs[name]["recent"][index - 1]
        if row["action"] not in ("choose", "pointer") or (name == "map" and not row["paused"]):
            raise ValueError("film a selection on the paused map or chart")
        result = dict(window=name, input=index, observation=observation)
        if observation in ("ambiguous", "missing") and not (rate or press or change):
            yield result
            continue
        if observation != "visible" or row["outcome"] in ("unchanged", "no frame"):
            raise ValueError("expected a changed picture for a visible sample")
        if rate:
            fps = float(rate)
            if not isfinite(fps) or fps <= 0:
                raise ValueError("invalid capture rate")
            start, end = int(press), int(change)
            result.update(frame_interval_ms=1000 / fps, frames=end - start)
            ms = (end - start) * result["frame_interval_ms"]
        else:
            start, end = float(press), float(change)
            ms = end - start
        if not isfinite(ms) or start < 0 or end < start:
            raise ValueError("invalid press or change time")
        yield dict(**result, press_to_visible_ms=ms)


if __name__ == "__main__":
    directory = Path(sys.argv[1])
    logs = {name: json.loads((directory / f"{name}.json").read_text()) for name in ("map", "chart")}
    report = {name: summarize(log) for name, log in logs.items()}
    camera = directory / "camera.csv"
    if camera.exists():
        with camera.open(newline="") as stream:
            report["camera"] = list(camera_times(logs, stream))
    print(json.dumps(report, indent=2, sort_keys=True))
