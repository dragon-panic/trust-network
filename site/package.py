"""Refresh the lab download and its citations from one committed revision."""
import subprocess
import tarfile
from pathlib import Path

site = Path(__file__).resolve().parent
downloads = site / "sources"
downloads.mkdir(exist_ok=True)
paths = [
    "Cargo.toml", "Cargo.lock", "README.md", "MILESTONES.md", "applications",
    "capabilities", "crates", "docs", "experiments", "features", "interop",
    "services", "src", "tests", "tools",
]
citations = {
    "trust-internet-design.txt": "docs/trust-internet-design.md",
    "trust-internet-publishing.txt": "docs/trust-internet-publishing.md",
    "kerux-exit.txt": "docs/experiments/kerux-exit.md",
    "kerux-exit-measurements.json": "experiments/kerux/kerux-exit-measurements.json",
    "identity-resources.txt": "docs/experiments/identity-resources.md",
    "first-application.txt": "docs/applications/first-application.md",
    "files.txt": "docs/applications/files.md",
    "publication-guide.txt": "docs/applications/publications.md",
    "publication-proofs.txt": "docs/protocols/publications.md",
    "publication-trials.txt": "docs/experiments/publications.md",
    "load.json": "experiments/publications/load.json",
    "expiry.json": "experiments/publications/expiry.json",
}
archive = downloads / "trust-network.tar.gz"
subprocess.run(
    ["git", "archive", "--format=tar.gz", "--prefix=trust-network/",
     f"--output={archive}", "HEAD", *paths], cwd=site.parent, check=True,
)
with tarfile.open(archive) as bundle:
    for name, path in citations.items():
        (downloads / name).write_bytes(bundle.extractfile("trust-network/" + path).read())
    (downloads / "revision.txt").write_text(bundle.pax_headers["comment"] + "\n")
