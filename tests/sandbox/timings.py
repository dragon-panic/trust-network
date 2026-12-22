"""Summarize one tn-ipc-test --timings log without running checkout binaries."""
import argparse
from collections import Counter
import json
import sys


def summarize(lines, limit=10, *, coverage=None):
    totals = Counter()
    counts = Counter()
    features = Counter()
    scenarios = []
    applications = []
    observed = 0
    build_id = None
    end = None
    failed = False
    for line in lines:
        if not line.startswith("tn-time "):
            continue
        if end is not None:
            raise ValueError("expected one invocation per log")
        row = json.loads(line.removeprefix("tn-time "))
        phase = row["phase"]
        ms = row["ms"]
        if type(ms) is not int or ms < 0:
            raise ValueError("invalid duration")
        counts[phase] += 1
        if phase != "acceptance":
            failed |= row["passed"] is not True
        if phase == "artifacts":
            build_id = row.get("build_id")
        if phase == "application":
            applications.append((row["check"], ms))
        if phase == "scenario":
            features[row["feature"]] += ms
            scenarios.append(row)
            if coverage is not None:
                coverage[row["feature"], row["line"], row["name"]] += 1
            observed += 1
        elif phase == "total":
            end = row
        else:
            if phase == "acceptance":
                if not observed or row["scenarios"] != observed:
                    raise ValueError("missing or duplicate scenario timings")
                observed = 0
            totals[phase] += ms
    if end is None:
        raise ValueError("missing final timing record")
    suite = end["suite"]
    if not failed:
        required = {"probe"}
        if suite == "workspace":
            required.add("snapshot")
        if suite in ("architecture", "ipc"):
            required.add("architecture")
        if suite in ("workspace", "ipc", "experiment"):
            required.add("build")
        if suite == "apps":
            required.update(("artifacts", "setup", "teardown"))
            names = [name for name, _ in applications]
            if not names or len(set(names)) != len(names) or names != end.get("checks"):
                raise ValueError("missing or duplicate application timings")
            if observed or sum(features.values()) > totals["acceptance"]:
                raise ValueError("incomplete nested acceptance timings")
            if counts["executables"] or counts["build"]:
                raise ValueError("unexpected build in application runtime")
        if suite == "spec":
            required.add("artifacts")
            if end.get("features") and end["features"] != counts["tests"]:
                raise ValueError("missing feature results")
            if counts["executables"] or counts["build"]:
                raise ValueError("unexpected build in acceptance runtime")
        if suite == "experiment" and not counts["experiment"]:
            raise ValueError("missing experiment timing")
        if any(counts[p] != 1 for p in required):
            raise ValueError("missing or duplicate phase timings")
        if suite in ("workspace", "spec", "ipc"):
            if suite != "spec" and counts["executables"] != counts["tests"]:
                raise ValueError("incomplete executable timings")
            if not scenarios or counts["tests"] != counts["acceptance"]:
                raise ValueError("incomplete acceptance timings")
            if observed or sum(features.values()) > totals["acceptance"]:
                raise ValueError("overlapping or incomplete scenario timings")
    count = f"{len(applications)} checks" if suite == "apps" else f"{len(scenarios)} scenarios"
    report = [f"{suite}   {end['ms'] / 1000:.3f} s   "
              f"{'failed' if failed else 'passed'}   {count}"]
    if end.get("tier"):
        report.append(f"{end['tier']} tier   {len(features)} features")
    if build_id:
        label = "Application" if suite == "apps" else "Acceptance"
        report.append(f"{label} build {build_id}")
    parallel = end.get("jobs", 1) > 1
    if parallel:
        report.append(f"{end['jobs']} workers   tests and acceptance sum elapsed worker time")
    for name in ("probe", "snapshot", "artifacts", "build", "architecture",
                 "setup", "application", "teardown", "tests", "executables", "acceptance", "experiment"):
        if name in totals:
            indent = "  " if name in ("executables", "acceptance") else ""
            report.append(f"{totals[name] / 1000:10.3f} s  {indent}{name}")
    if applications:
        report.append("\nApplication checks including their private fixtures")
        for name, ms in sorted(applications, key=lambda item: -item[1])[:limit]:
            report.append(f"{ms / 1000:10.3f} s  {name}")
    if scenarios:
        report.append("\nSlowest features by combined scenario time")
        for name, ms in features.most_common(limit):
            report.append(f"{ms / 1000:10.3f} s  {name}")
        report.append("\nSlowest scenarios")
        for row in sorted(scenarios, key=lambda r: -r["ms"])[:limit]:
            report.append(f"{row['ms'] / 1000:10.3f} s  {row['feature']}:{row['line']}  {row['name']}")
    return "\n".join(report), failed


def compare(lines, baseline, limit=10):
    previous = Counter()
    current = Counter()
    _, invalid = summarize(baseline, coverage=previous)
    if invalid or not previous:
        raise ValueError("baseline must be a successful run with scenarios")
    report, failed = summarize(lines, limit, coverage=current)
    missing = previous - current
    if missing:
        feature, line, name = next(iter(missing))
        raise ValueError(f"missing {missing.total()} baseline scenarios including {feature}:{line} {name}")
    return (report + f"\n\nRetained {previous.total()} baseline scenarios, "
            f"added {(current - previous).total()}", failed)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", nargs="?", type=argparse.FileType("r"), default=sys.stdin)
    parser.add_argument("--limit", type=int, default=10)
    parser.add_argument("--baseline", type=argparse.FileType("r"),
                        help="require all scenarios in a successful timing log")
    args = parser.parse_args()
    if args.limit < 1:
        parser.error("limit must be positive")
    try:
        if args.baseline is None:
            result, failed = summarize(args.log, args.limit)
        else:
            result, failed = compare(args.log, args.baseline, args.limit)
    except (KeyError, TypeError, ValueError) as error:
        parser.error(str(error))
    print(result)
    sys.exit(int(failed))
