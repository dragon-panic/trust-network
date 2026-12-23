"""Create a deterministic synthetic handoff with no host-specific transport."""
import hashlib
from pathlib import Path
import sys
import tarfile

root = Path(__file__).resolve().parents[3]
paths = ["wit-host/host.wit", "compat/cases.json", "compat/README.md"]
paths.extend(f"fixtures/{guest}.{suffix}" for guest in ("notes", "caller", "publisher", "reader")
             for suffix in ("tnapp", "wasm", "json"))
paths.append("fixtures/resources.wasm")
paths.extend(f"fixtures/{guest}.{suffix}" for guest in ("notes-readonly", "resources-nolist")
             for suffix in ("tnapp", "json"))
target = Path(sys.argv[1])
with tarfile.open(target, "w", format=tarfile.USTAR_FORMAT) as archive:
    for name in sorted(paths):
        source = root / ("applications" if name.startswith("fixtures/") else "guest-kit") / name
        info = tarfile.TarInfo(name)
        info.size = source.stat().st_size
        with source.open("rb") as payload:
            archive.addfile(info, payload)
print(hashlib.sha256(target.read_bytes()).hexdigest(), target)
