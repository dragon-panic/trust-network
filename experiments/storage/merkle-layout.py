"""Run on Linux from the project root with 1.1 GiB free temporary space."""
import json
import os
import subprocess
import tempfile


def trial(path, size, count, name):
    result = subprocess.run(["cargo", "test", "--locked", "--offline", "--release",
                             "-p", "trust-cas", "--lib", "measure::layouts",
                             "--", "--ignored", "--nocapture"], check=True,
                            env=dict(os.environ, TN_SIZE=str(size), TN_COUNT=str(count),
                                     TN_OBJECTS=path, TN_LAYOUT=name),
                            stdout=subprocess.PIPE, text=True)
    rows = {}
    for line in result.stdout.splitlines():
        if not line.startswith("sample "):
            continue
        _, field, *values = line.split()
        rows[field] = [int(x) for x in values]
    assert rows
    return rows


def measure():
    for size in [4096, 262144]:
        for count in [64, 65, 4096, 4097]:
            with tempfile.TemporaryDirectory() as tmp:
                common = trial(tmp, size, count, "prepare")
                for layout in ["chain", "flat", "tree"]:
                    row = trial(tmp, size, count, layout)
                    assert row["full_cold"][1] == count*size + row["index"][1]
                    assert not any(v[1] for k, v in row.items() if k.endswith("_warm"))
                    yield dict(block_bytes=size, positions=count, layout=layout, **common, **row)


if __name__ == "__main__":
    print(json.dumps(list(measure()), indent=2))
