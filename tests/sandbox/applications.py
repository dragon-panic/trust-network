"""Fixed application checks for the IPC guest. No Cargo or host build tree."""
from pathlib import Path
import os
import shutil
import subprocess
import sys
import tempfile

LOCAL = Path("experiments/local-applications")
RUNTIME = Path("tests/application-runtime")
GROUPS = {
    "contracts": ("forms", "player", "editions"),
    "installed": ("draft", "images", "releases", "desktop", "preferences", "roundtrip"),
    "integration": ("notes", "orders", "publications"),
}
# Group membership is intentionally explicit. The real clock, provider economics
# and the four full installations are individually selected system experiments.
CHECKS = {
    "forms": (RUNTIME / "contracts.py",),
    "player": (RUNTIME / "player.py",),
    "editions": (RUNTIME / "publications.py",),
    "draft": (RUNTIME / "restart.py",),
    "images": (RUNTIME / "images.py",),
    "releases": (RUNTIME / "releases.py",),
    "desktop": (LOCAL / "desktop_check.py",),
    "preferences": (LOCAL / "preferences_check.py",),
    "roundtrip": (LOCAL / "roundtrip.py",),
    "compat": (LOCAL / "compat/compare.py",),
    "activity": (LOCAL / "activity_check.py",),
    "helpers": (RUNTIME / "installed.py",),
    "notes": (LOCAL / "restart.py",),
    "orders": (LOCAL / "orders.py", "--smoke"),
    "orders-full": (LOCAL / "orders.py",),
    "publications": (LOCAL / "publications.py",),
    "text-playlist": (RUNTIME / "playlist.py", "--text"),
    "playlist": (RUNTIME / "playlist.py",),
    "mixed": (RUNTIME / "mixed.py",),
    "community": (RUNTIME / "community.py",),
    "story": (LOCAL / "combined.py",),
    "matrix": (LOCAL / "combined.py", "--matrix"),
    "files": (LOCAL / "files.py",),
    "live": (LOCAL / "live.py",),
    "offline": (LOCAL / "offline.py",),
    "offline-full": (LOCAL / "offline.py", "--full"),
    "media": (LOCAL / "media/test.py",),
    "isolation": (LOCAL / "isolation.py",),
    "distribution": (LOCAL / "releases.py",),
    "economics": (LOCAL / "estimator.py",),
}


def selection(names):
    chosen = []
    for name in names or ["contracts"]:
        for check in GROUPS.get(name, (name,)):
            if check not in CHECKS:
                raise ValueError(f"unknown application check {check}. Choose from " +
                                 ", ".join([*GROUPS, *CHECKS]))
            if check not in chosen:
                chosen.append(check)
    for short, full in [("story", "matrix"), ("orders", "orders-full"), ("offline", "offline-full")]:
        if full in chosen and short in chosen:
            chosen.remove(short)
    return chosen


def execute(directory, checks, measure):
    from build_apps import PROGRAMS, install
    scratch = tempfile.TemporaryDirectory()
    try:
        with measure("setup"):
            root = Path(scratch.name)
            # Create fresh per-run installations. The executable mounts and
            # their digests remain read-only. Keep fault helpers separate.
            text = root / "text"
            text.mkdir()
            install.copy_packages(directory / "admissions.json", text / "packages")
            for name in ("tn-worker", "admissions.json"):
                shutil.copy(directory / name, text)
            player = root / "player"
            shutil.copytree(text, player)
            # Reading /proc/self/exe after a host rebuild can yield a deleted
            # path on a pinned mount. Use stable sibling paths in this guest.
            shutil.copy(directory / "tn-app-text", text / "tn-app")
            variants = {"tn-app-text", "tn-present-display", "tn-present-fault", "tn-decode-compare"}
            for name in PROGRAMS:
                if name not in variants and not (player / name).exists():
                    shutil.copy(directory / name, player)
            # Original experiments use these locations relative to the private
            # target. Only their source-build path invokes the compiler.
            target = directory.parent
            (target / "debug").symlink_to(player)
            media = target / "tn-media"
            media.mkdir()
            (media / "release").symlink_to(player)
            for mode, binary, suffix in [("compare", "tn-decode", "compare"),
                                         ("desktop", "tn-present", "display"),
                                         ("faults", "tn-present", "fault")]:
                folder = media / mode / "release"
                folder.mkdir(parents=True)
                shutil.copy(directory / (binary + "-" + suffix), folder / binary)
            shutil.copy(directory / "tn-decode", media / "desktop/release/tn-decode")
        env = dict(os.environ, TN_APP_BIN=str(player), TN_TEST_BIN=str(player), TN_TEXT_BIN=str(text))
        for check in checks:
            script, *args = CHECKS[check]
            if check == "helpers":
                args = [text, player]
            elif check in ("compat", "activity"):
                args = [player]
            elif check in GROUPS["contracts"] + GROUPS["installed"]:
                args = [text]
            print("+", check, script, flush=True)
            with measure("application", check=check):
                subprocess.run([sys.executable, "-B", script, *args], env=env, check=True)
    finally:
        with measure("teardown"):
            scratch.cleanup()
