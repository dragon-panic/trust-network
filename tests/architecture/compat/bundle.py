"""Create a deterministic handoff of the standalone guest kit and synthetic cases."""
import hashlib
from pathlib import Path
import sys
import tarfile

root = Path(__file__).resolve().parents[3]
# Keep the handoff independent of build output and local author experiments.
paths = [
    "Cargo.lock", "Cargo.toml", "README.md", "bindings.rs", "form.rs", "build.sh",
    "pack/Cargo.toml", "pack/src/main.rs", "translate.py", "wit-host/host.wit",
    "example/Cargo.toml", "example/declaration.json", "example/src/lib.rs",
    "example/examples/errand.json", "example/examples/errand.rs",
    "compat/cases.json", "compat/README.md",
]
paths.extend("compat/a2ui/" + name for name in (
    "README.md", "profile.json", "forms.json", "roles.json", "shopping.json", "check.py", "producer.py",
    "consumer.py", "publisher.json",
    "notes/README.md", "notes/native.json", "notes/trace.json",
    "graphics/README.md", "graphics/catalog.json", "graphics/check.py",
    "graphics/text.json", "graphics/map.json", "graphics/selected.json",
    "upstream/README.md", "upstream/SHA256SUMS", "upstream/validate.py", "upstream/ajv.cjs",
))
upstream = Path("compat/a2ui/upstream")
for line in (root / "guest-kit" / upstream / "SHA256SUMS").read_text().splitlines():
    digest, name = line.split()
    if Path(name).is_absolute() or ".." in Path(name).parts:
        raise ValueError(name)
    if hashlib.sha256((root / "guest-kit" / upstream / name).read_bytes()).hexdigest() != digest:
        raise ValueError(f"Upstream file changed: {name}")
    paths.append(str(upstream / name))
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
        if source.is_symlink():
            raise ValueError(name)
        if name == "build.sh":
            info.mode = 0o755
        info.size = source.stat().st_size
        with source.open("rb") as payload:
            archive.addfile(info, payload)
print(hashlib.sha256(target.read_bytes()).hexdigest(), target)
