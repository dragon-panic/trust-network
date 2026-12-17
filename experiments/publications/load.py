"""Live readers on independent homes. Run with tn-ipc-test experiment."""
import collections
import contextlib
import json
import math
import os
from pathlib import Path
import subprocess as sp
import tempfile
import time

BIN = Path("target/debug").resolve()
APP = BIN / "examples/publication-trial"


def metrics(path):
    result = collections.Counter()
    for line in path.read_text().splitlines():
        name, kind, number = line.split()
        if name == "sign":
            result["signatures"] += int(number)
        if name in ("directory_calls", "ids_calls", "operator_bytes", "mirror", "archive"):
            result[name + "." + kind] += int(number)
    return result


def times(values):
    ordered = sorted(values)
    return [ordered[math.ceil(len(values) * q) - 1] for q in (0.5, 0.95, 1)]


def receive(process):
    line = process.stdout.readline()
    if not line:
        raise RuntimeError((process.args[0], process.poll()))
    return json.loads(line)


def trial(count, mode, expiry=False):
    with tempfile.TemporaryDirectory() as folder, contextlib.ExitStack() as stack:
        base = Path(folder)
        log = base / "traffic"
        log.touch()
        env = dict(os.environ, KERUX_COUNTERS=str(log))
        command = [BIN / "tn", "--home", base / "client", "-o", "json"]
        pin = base / "client/networks/home"
        sp.run([*command, "init", "--network", "home", "--console-stdin"], check=True,
               input=b"test fixture\ntest fixture\n", stdout=sp.DEVNULL, cwd=base, env=env)

        def launch(args, cwd=base):
            diagnostics = stack.enter_context((base / "process.log").open("ab"))
            proc = sp.Popen(args, cwd=cwd, env=env, stdin=sp.PIPE, stdout=sp.PIPE,
                            stderr=diagnostics if args[0] == BIN / "tn" else None)

            def stop():
                proc.stdin.close()
                if proc.poll() is None:
                    proc.terminate()
                proc.wait(timeout=10)
                proc.stdout.close()
            stack.callback(stop)
            return proc

        node = launch([*command, "start", "--console-stdin"])
        node.stdin.write(b"yes\n" * 1600)
        node.stdin.flush()
        assert receive(node)["status"] == "ready"

        def service(name, role):
            proc = launch([BIN / "tn-node", "--home", base / name, role, "--network", pin])
            return json.dumps(receive(proc)["service"])

        archive = service("stock", "archive")
        pushed = [service("pushed", "directory")] if mode == "push" else []
        before = metrics(log)
        release = json.loads(sp.check_output([APP, pin, "publish", archive, *pushed], cwd=base, env=env))
        release["cost"] = metrics(log) - before
        before = metrics(log)
        mirrors = pushed or [service(f"d{i}", "directory") for i in range(
            {"direct": 0, "shared": 1, "independent": count, "pair": 2}[mode])]
        readers = []
        for i in range(count):
            home = base / f"r{i}"
            home.mkdir(mode=0o700)
            mirror = mirrors[i % len(mirrors)] if mirrors else "null"
            extra = [release["ids"]] if i < len(mirrors) else []
            reader = launch([APP, pin, release["subject"], archive, mirror, *extra], cwd=home)
            receive(reader)
            readers.append(reader)
        result = dict(readers=count, mirrors=len(mirrors), mode=mode, stock=release["stock"],
                      payload_bytes=release["bytes"], publish=release["cost"], attach=metrics(log)-before)
        stages = ["circuits", "cold", "warm", "payload"]
        if expiry:
            stages.extend(["expiry", "unchanged"])
        if mirrors:
            stages.append("offline")
        for stage in stages:
            if stage == "expiry":
                # All prior observations are older than the four-second reader limit.
                time.sleep(5)
            if stage == "offline":
                sp.run([*command, "stop"], cwd=base, check=True, stdout=sp.DEVNULL)
                node.wait(timeout=10)
            before = metrics(log)
            start = time.perf_counter_ns()
            for r in readers:
                r.stdin.write(stage.encode() + b"\n")
                r.stdin.flush()
            replies = [receive(r) for r in readers]
            wall = (time.perf_counter_ns()-start)//1000
            delta = metrics(log) - before
            alerts = sum(r.get("alerts", 0) for r in replies)
            assert alerts == (count if stage == "cold" else 0)
            result[stage] = dict(cost=delta, wall_us=wall, alerts=alerts,
                                 us=times([r.get("us", r.get("circuits_us")) for r in replies]))
            if stage == "circuits":
                result["attach_us"] = times([r["attached_us"] for r in replies])
            if stage in ("warm", "offline", "unchanged") and mirrors:
                assert not delta["operator_bytes.network"] and not delta["operator_bytes.ids"], delta
            if stage == "expiry":
                assert delta["mirror.origin_refresh"] == len(mirrors), delta
            if stage == "cold" and mirrors:
                assert delta["mirror.origin_refresh"] == (0 if pushed else 2 * len(mirrors)), delta
        print("TRIAL", json.dumps(result, sort_keys=True), flush=True)
        if not mirrors:
            sp.run([*command, "stop"], cwd=base, check=True, stdout=sp.DEVNULL)
            node.wait(timeout=10)


if __name__ == "__main__":
    sp.run(["cargo", "build", "--locked", "--offline", "-p", "trust-tests",
            "--example", "publication-trial"], check=True)
    for n in [1, 10, 100]:
        for route in ["shared", "push", "independent", "direct"]:
            trial(n, route)
