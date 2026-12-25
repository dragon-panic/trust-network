"""Refresh the lab download and its citations from one committed revision."""
import subprocess
import tarfile
from pathlib import Path

site = Path(__file__).resolve().parent
downloads = site / "sources"
downloads.mkdir(exist_ok=True)
paths = [
    "Cargo.toml", "Cargo.lock", "README.md", "GETTING_STARTED.md", "CONTRIBUTING.md",
    "AGENTS.md", "MILESTONES.md", "runtime", "guest-kit", "applications",
    "capabilities", "crates", "docs", "experiments", "features", "interop",
    "services", "src", "tests", "tools", "site/desktop", "site/assets",
    # Follow the plan references in the research, decision and trial documents.
    "plans/archive-distribution.md", "plans/file-sharing.md", "plans/ids-archive.md",
    "plans/local-applications.md", "plans/merkle-archives.md", "plans/sandbox-storage.md",
    "plans/test-suite.md", "plans/transport-independence.md",
]
# The working copy may link to plans or illustrations absent from the packaged revision.
revision = subprocess.check_output(
    ["git", "rev-parse", "HEAD"], cwd=site.parent, text=True,
).strip()
paths.extend(subprocess.check_output(
    ["git", "ls-tree", "--name-only", revision, "--",
     "plans/desktop.md", "plans/application-platform.md", "plans/application-baseline.md",
     "plans/application-consolidation.md", "plans/application-presentation.md",
     "plans/a2ui-compatibility.md", "plans/graphical-applications.md", "plans/presentation-and-localization.md",
     "plans/application-releases.md", "plans/application-release-review.md", "plans/content-publishing.md",
     "plans/group-channels.md", "site/concepts"],
    cwd=site.parent, text=True,
).splitlines())
citations = {
    "getting-started.txt": "GETTING_STARTED.md",
    "contributing.txt": "CONTRIBUTING.md",
    "trust-internet-design.txt": "docs/design/trust-network-design.md",
    "trust-internet-publishing.txt": "docs/design/trust-network-publishing.md",
    "kerux-exit.txt": "docs/experiments/kerux-exit.md",
    "kerux-exit-measurements.json": "experiments/media/kerux-exit-measurements.json",
    "identity-resources.txt": "docs/experiments/identity-resources.md",
    "first-application.txt": "docs/applications/first-application.md",
    "desktop-publishing.txt": "docs/applications/tn-app.md",
    "communities.txt": "docs/applications/communities.md",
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
     f"--output={archive}", revision, *paths], cwd=site.parent, check=True,
)
with tarfile.open(archive) as bundle:
    for name, path in citations.items():
        (downloads / name).write_bytes(bundle.extractfile("trust-network/" + path).read())
    (downloads / "revision.txt").write_text(bundle.pax_headers["comment"] + "\n")
