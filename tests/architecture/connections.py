"""Flag changes to direct local connection sites, including imports under aliases."""
from collections import Counter
from pathlib import Path
import re

# Count sites, not just files. An existing listener is no license to dial.
REVIEWED = {
    "src/agent.rs": "UnixStream connect",
    "runtime/tn-agent/src/main.rs": "UnixStream UnixListener bind",
    "runtime/tn-agent/src/policy.rs": "UnixStream",
    "runtime/tn-agent/src/sign.rs": "UnixStream pair",
    "runtime/tn-agent/src/task.rs": "UnixStream",
    "runtime/tn-agent/src/recovery/restore.rs": "local_path",
    "tools/tn-node/src/main.rs": "UnixStream UnixListener bind connect pipe listen local_path local_path",
    "tools/tn-node/src/requests.rs": "UnixStream local_path local_path",
    "tools/tn-node/src/setup.rs": "local_path local_path",
    "tools/tn-node/src/subject.rs": "local_path",
    "runtime/tn/src/node/named.rs": "local_path",
    "tools/tn-node/src/provider.rs": "local_path local_path",
    "tools/tn-node/src/recovery.rs": "local_path",
    "tools/tn-node/src/standalone.rs": "pipe listen",
    "tests/src/operators/mod.rs": "pipe listen",
    "services/service-host/src/lib.rs": "connect_local",
    "services/recovery/src/main.rs": "pipe listen",
    "crates/trust-client/src/recovery.rs": "connect_local",
    "crates/trust-client/src/local_operator.rs": "UnixStream connect local_path",
    "crates/trust-client/src/invitation.rs": "local_path",
    "crates/trust-client/src/lib.rs": "local_path local_path local_path local_path local_path",
    "crates/trust-backup/src/tests.rs": "local_path",
    "tests/acceptance/key_recognition.rs": "pipe listen local_path",
    "tests/acceptance/service_registration.rs": "pipe listen",
    "tests/acceptance/authorization/restricted.rs": "pipe listen dial",
    "tests/acceptance/collection_exit.rs": "pipe dial",
    # Three fixed operator pipes and a setup socket closed after enrollment.
    "tests/netlab/workloads/desktop_link.rs": "UnixListener UnixStream pipe connect connect bind dial listen",
    "tests/netlab/workloads/screen/workshop.rs": "pipe listen dial",
}


def sites(source):
    source = re.sub(r'//[^\n]*|/\*.*?\*/', '', source, flags=re.S)
    for statement in re.findall(r'\buse\s+([^;]+);', source):
        yield from re.findall(r'\b(UnixStream|UnixListener|pipe)\b', statement)
        # Once imported directly, bare connect() calls have no module to count.
        if re.search(r'\bpipe\s*::\s*(?:connect\b|\*|\{[^}]*?(?:\bconnect\b|\*))', statement):
            yield "imported dial"
        # A renamed import can replace a reviewed bare import in the same file.
        if re.search(r'\b(?:UnixStream|UnixListener|pipe|Listener|connect)\s+as\s+', statement):
            if re.search(r'\b(UnixStream|UnixListener|pipe)\b', statement):
                yield "alias"
    yield from re.findall(r'\b(connect_local|local_path)\b', source)
    yield from re.findall(r'\bUnix(?:Stream|Listener)\s*::\s*(connect|pair|bind)\b', source)
    for _ in re.finditer(r'\bpipe\s*::\s*(?:connect\b|\*)', source):
        yield "dial"
    for _ in re.finditer(r'\bListener\s*::\s*bind\b', source):
        yield "listen"


def check_connections(root):
    failures = []
    for tree in ("src", "crates", "services", "capabilities", "runtime", "guest-kit", "applications", "tools", "tests", "experiments"):
        for path in (root / tree).rglob("*.rs"):
            relative = path.relative_to(root)
            name = relative.as_posix()
            if "target" in relative.parts or name in (
                "crates/trust-transport/src/endpoint.rs",
                "crates/trust-transport/src/routes.rs",
            ):
                continue
            extra = Counter(sites(path.read_text())) - Counter(REVIEWED.get(name, "").split())
            if extra:
                failures.append(f"{name}: review local transport use: {', '.join(extra.elements())}")
    return failures
