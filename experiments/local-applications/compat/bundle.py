"""Create a deterministic synthetic handoff with no host-specific transport."""
import hashlib
from pathlib import Path
import sys
import tarfile

base = Path(__file__).resolve().parent.parent
paths = ["wit-host/host.wit", "compat/cases.json", "compat/README.md"]
paths.extend(f"fixtures/{guest}.{suffix}" for guest in ("notes", "caller")
             for suffix in ("tnapp", "wasm", "json"))
target = Path(sys.argv[1])
with tarfile.open(target, "w", format=tarfile.USTAR_FORMAT) as archive:
    for name in sorted(paths):
        source = (base if name.startswith("fixtures/") else base.parents[1] / "applications/guest-kit") / name
        info = tarfile.TarInfo(name)
        info.size = source.stat().st_size
        with source.open("rb") as payload:
            archive.addfile(info, payload)
print(hashlib.sha256(target.read_bytes()).hexdigest(), target)
