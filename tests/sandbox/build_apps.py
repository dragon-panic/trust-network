"""Build one test-only host and the exact helpers it expects, outside the IPC guest."""
import os
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "runtime/tn-app/linux"))
import install

# Kept in sync with the launcher's fixed, owner-checked file list.
PROGRAMS = ("spec", "service-fixture", "trust-share", "tn", "tn-agent", "tn-node", "tn-app",
            "tn-app-text", "tn-worker", "tn-decode", "tn-present", "tn-screen", "tn-source",
            "tn-compat", "tn-present-display", "tn-present-fault", "tn-decode-compare",
            "admissions.json")


def compile_apps(target, stage, programs, profile):
    files = {name: programs[name] for name in PROGRAMS if name in programs}
    media = install.LINUX / "media"
    release = target / "release"
    files["admissions.json"] = install.LINUX / "reviewed.json"
    install.cargo(target, install.LINUX / "worker", "--bin", "tn-worker")
    files["tn-worker"] = release / "tn-worker"
    # Compile the normal desktop with just the worker pinned. A playback
    # build with a missing presenter exercises a different failure mode.
    install.cargo(target, ROOT, "-p", "tn-app", "--features", "desktop",
                  pins={"TN_WORKER_SHA256": install.sha256(files["tn-worker"])})
    files["tn-app-text"] = release / "tn-app"
    install.cargo(target, ROOT / "tests/architecture/compat", "-p", "tn-compat")
    files["tn-compat"] = release / "tn-compat"

    # Cargo reuses output names for different feature sets. Save each test
    # variant separately. Only the real virtual-device pair is pinned.
    def variant(name, suffix, features, pins=None):
        install.cargo(target, media, "--bin", name, "--features", features, pins=pins)
        key = name + suffix
        files[key] = stage / key
        shutil.copyfile(release / name, files[key])

    variant("tn-decode", "-compare", "compare")
    variant("tn-decode", "", "")
    pins = {"TN_DECODER_SHA256": install.sha256(files["tn-decode"]),
            "TN_WORKER_SHA256": install.sha256(files["tn-worker"])}
    cargo = ["cargo", "build", *profile, "--target-dir", target]
    subprocess.run([*cargo, "-p", "trust-tests", "--example", "tn-screen", "--example", "tn-source"],
                   check=True)
    for name, var in [("tn-source", "TN_SOURCE_SHA256"), ("tn-screen", "TN_SCREEN_SHA256")]:
        files[name] = target / "ipc/examples" / name
        pins[var] = install.sha256(files[name])
    variant("tn-present", "-display", "display", pins)
    variant("tn-present", "-fault", "headless,test-helpers")
    variant("tn-present", "", "headless", pins)
    pins["TN_PRESENTER_SHA256"] = install.sha256(files["tn-present"])
    subprocess.run([*cargo, "-p", "tn-app", "--features", "desktop,test-interrupt,playground"],
                   env={**os.environ, **pins}, check=True)
    if set(files) != set(PROGRAMS):
        raise ValueError("incomplete application installation")
    return files
