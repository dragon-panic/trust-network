#!/usr/bin/env python3
"""Check the resolved Cargo graph, including indirect dependencies and renamed crates."""
import json
from pathlib import Path
import subprocess
import sys
from connections import check_connections

ROOT = Path(__file__).resolve().parents[2]
CONSUMER = Path(__file__).parent.resolve() / "consumer"


def metadata(directory):
    return json.loads(subprocess.check_output(
        ["cargo", "metadata", "--format-version", "1", "--locked", "--offline", "--all-features"],
        cwd=directory,
    ))


def local_packages(graph):
    return {p["id"]: p for p in graph["packages"] if p["source"] is None}


def check():
    graph = metadata(ROOT)
    local = local_packages(graph)
    paths = {key: Path(pkg["manifest_path"]).parent.relative_to(ROOT)
             for key, pkg in local.items()}
    layers = {key: (path.parts[0] if path.parts else "sdk") for key, path in paths.items()}
    # Test-only edges belong in the tests package. Also inspect optional and build edges.
    by_id = {p["id"]: p["name"] for p in graph["packages"]}
    edges = {n["id"]: n["dependencies"] for n in graph["resolve"]["nodes"]}
    allowed = {
        "sdk": {"crates"},
        "crates": {"crates"},
        "services": {"crates", "services", "capabilities"},
        "capabilities": {"crates", "services", "capabilities"},
        "runtime": {"crates", "sdk"},
        "tools": {"crates", "services", "capabilities", "tools", "sdk"},
        "tests": {"crates", "services", "capabilities", "runtime", "tools", "sdk", "tests"},
    }
    failures = check_connections(ROOT)
    names = {p["name"] for p in local.values()}
    providers = {"trust-transit", "trust-file-inspection", "trust-service-host"}
    required = providers | {"trust-app-runtime",
                "trust-cas", "trust-webm", "trust-media-delivery", "trust-archive-client", "trust-local-storage", "trust-custody", "tn-app",
                "trust-network", "trust-payment", "trust-identity", "trust-directory", "trust-record-directory",
                "trust-circuit", "trust-swarm", "trust-share", "trust-calculator", "tn", "tn-agent", "tn-node", "trust-backup", "trust-recovery"}
    if required - names:
        failures.append(f"missing packages {sorted(required - names)}")
    locations = {"tn": "runtime", "tn-app": "runtime", "tn-agent": "runtime",
                 "trust-calculator": "services", "trust-share": "tools"}
    for key, pkg in local.items():
        name = pkg["name"]
        if name in locations and layers[key] != locations[name]:
            failures.append(f"{name} belongs under {locations[name]}/")
        if layers[key] not in allowed:
            failures.append(f"unexpected native workspace member {paths[key]}")
            continue
        if not (ROOT / paths[key] / "README.md").is_file():
            failures.append(f"missing README for {name}")
        for target in pkg["targets"]:
            if Path(target["src_path"]).resolve().is_relative_to(ROOT / "experiments"):
                failures.append(f"{name} target {target['name']} requires experiments/")
        pending = [(dep, [name]) for dep in edges[key]]
        visited = set()
        while pending:
            dep, chain = pending.pop()
            if dep in visited:
                continue
            visited.add(dep)
            if name in {"trust-app-runtime", "trust-network", "tn-app"} and by_id[dep] in {
                    "wasmtime", "wasmi", "rav1d-safe", "sdl3", "sdl3-sys", "tn-worker", "tn-decode"}:
                failures.append("embedded engine or media dependency " + " -> ".join(chain + [by_id[dep]]))
            if dep in local:
                dest = local[dep]["name"]
                chain = chain + [dest]
                denied = layers[dep] not in allowed[layers[key]]
                # These providers do not participate in content storage or delivery.
                if name in {"trust-payment", "trust-identity", "trust-directory", "trust-record-directory", "trust-circuit"}:
                    denied |= (layers[dep] == "capabilities" or
                               dest in {"trust-archive", "trust-archive-contracts", "trust-archive-client"})
                if name == "trust-directory" and dest == "trust-identity":
                    denied = True
                if name == "tn":
                    denied |= (len(chain) == 2 and dest != "trust-network") or layers[dep] not in {"sdk", "crates"}
                if name in {"tn-node", "trust-share"}:
                    denied |= layers[dep] in {"runtime", "tools", "tests"}
                if name in {"trust-network", "trust-recovery"} and dest == "trust-backup":
                    denied = True
                if name in {"tn-app", "trust-app-runtime", "trust-network"} and dest in providers:
                    denied = True
                if name == "trust-network" and dest in {"trust-store", "trust-local-storage", "trust-app-runtime"}:
                    denied = True
                if denied:
                    failures.append("forbidden dependency " + " -> ".join(chain))
            pending.extend((child, chain) for child in edges[dep])

    outside = metadata(CONSUMER)
    root = outside["resolve"]["root"]
    consumer = local_packages(outside)[root]
    if (outside["workspace_members"] != [root] or
            [d["name"] for d in consumer["dependencies"]] != ["trust-network"] or
            Path(consumer["dependencies"][0]["path"]) != ROOT):
        failures.append("outside-client must be a separate workspace using only the root SDK")
    if failures:
        sys.exit("\n".join(failures))
    print(f"Verified {len(local)} local packages and an independent SDK consumer")


if __name__ == "__main__":
    check()
