"""Drive the signed guest and GTK together on an offline private display."""
from pathlib import Path
import os
import subprocess
import sys
import tempfile
import time

from live import Link, show
sys.path.insert(0, str(Path("tests/fixtures").resolve()))
from participants import require_offline

ROOT = Path("experiments/graphics")


def check(binary, package):
    link = Link(binary, package)
    try:
        saved = link.pixels
        ticket = link.status["ticket"]
        link.send("save")
        assert link.status["review"]
        link.send("allow", ticket=ticket)
        assert link.status["review"] and not link.status["saved"] and not link.pixels
        link.send("deny")
        assert link.pixels == saved
        show(link, test=True)
        print("Live GTK", package.name, "passed")
    finally:
        link.close()


def main():
    require_offline()
    subprocess.run(["cargo", "build", "--locked", "--offline", "--manifest-path", ROOT / "Cargo.toml",
                    "--bin", "live", "--target-dir", "target/graphics", "--config", "profile.dev.debug=false"],
                   check=True)
    with tempfile.TemporaryDirectory() as work:
        directory = Path(work)
        fonts = directory / "fonts.conf"
        fonts.write_text(f"<fontconfig><dir>/usr/share/fonts</dir><cachedir>{work}</cachedir></fontconfig>")
        os.environ.update(XDG_RUNTIME_DIR=work, GDK_BACKEND="broadway", BROADWAY_DISPLAY=":4",
                          GTK_A11Y="test", FONTCONFIG_FILE=str(fonts))
        display = directory / "display"
        daemon = subprocess.Popen(["gtk4-broadwayd", "--unixsocket", display, ":4"])
        try:
            for _ in range(200):
                assert daemon.poll() is None
                if display.is_socket():
                    break
                time.sleep(.01)
            assert display.is_socket()
            for name in ("valley", "chart"):
                check("target/graphics/debug/live", ROOT / f"fixtures/{name}.pkg")
        finally:
            daemon.terminate()
            daemon.wait(timeout=5)


if __name__ == "__main__":
    main()
