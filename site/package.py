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
citations = [
    "docs/trust-internet-design.md",
    "docs/trust-internet-publishing.md",
    "docs/experiments/kerux-exit.md",
    "experiments/kerux/kerux-exit-measurements.json",
    "docs/experiments/identity-resources.md",
    "docs/applications/first-application.md",
    "docs/applications/files.md",
]
archive = downloads / "trust-network.tar.gz"
subprocess.run(
    ["git", "archive", "--format=tar.gz", "--prefix=trust-network/",
     f"--output={archive}", "HEAD", *paths], cwd=site.parent, check=True,
)
with tarfile.open(archive) as bundle:
    for path in citations:
        dest = downloads / Path(path).name
        if dest.suffix == ".md":
            dest = dest.with_suffix(".txt")
        dest.write_bytes(bundle.extractfile("trust-network/" + path).read())
    (downloads / "revision.txt").write_text(bundle.pax_headers["comment"] + "\n")
