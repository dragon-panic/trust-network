"""Drive the signed guest and GTK together on an offline private display."""
from pathlib import Path
from io import StringIO
import os
import subprocess
import sys
import tempfile
import time

from live import Link, PaintLog, show
from summarize_live import camera_times, summarize
sys.path.insert(0, str(Path("tests/fixtures").resolve()))
from participants import require_offline

ROOT = Path("experiments/graphics")


def check_timing():
    log = PaintLog(b"a")
    size = [800, 450]
    assert not log.update("choose", 0, b"a", size)
    assert log.update("pointer", 100, b"b", size)
    assert not log.update("pointer-up", 200, b"", size)
    log.finish("after-paint", 2_000_100)
    log.finish("after-paint", 3_000_100)
    assert log.update("pan", 4_000_000, b"c", size)
    assert log.update("tick", 4_001_000, b"d", size)
    assert log.update("pause", 4_002_000, b"e", size)
    assert not log.update("save", 4_003_000, b"", size)
    log.finish("after-paint", 5_000_000)
    assert [r["outcome"] for r in log.rows] == ["unchanged", "after-paint", "replaced", "hidden"]
    assert [r.get("gtk_after_paint_ms") for r in log.rows] == [None, 2, None, None]
    report = summarize(dict(inputs=log.count, recent=log.rows))
    assert report["gtk_after_paint_ms"] == dict(samples=1, median=2, maximum=2)
    assert report["viewport_counts"] == {"800x450": 4}
    assert summarize(dict(inputs=1, recent=[log.rows[0]]))["gtk_after_paint_ms"]["median"] is None
    try:
        summarize(dict(inputs=log.count, recent=list(log.rows)[1:]))
    except ValueError:
        pass
    else:
        raise AssertionError("accepted a truncated trial")

    review = dict(after_input=0, decision="cancel", entered="cancel", returned="save")
    only = summarize(dict(inputs=0, recent=[], reviews=[review], review_count=1))
    assert only["review_focus"]["cancel"] == dict(total=1, entered_cancel=1, returned_save=1)
    assert only["gtk_after_paint_ms"]["samples"] == 0 and "review_focus" not in report

    # Synthetic annotations exercise the calculation only.
    logs = dict(chart=dict(recent=log.rows), map=dict(recent=[dict(log.rows[1], paused=True)]))

    def camera(rows):
        return list(camera_times(logs, StringIO("window,input,observation,fps,press,change\n" + rows)))

    frames, stamps, unknown = camera("map,1,visible,200,7,10\nchart,2,visible,,8.5,13\nchart,1,missing,,,")
    assert frames["press_to_visible_ms"] == 15 and frames["frame_interval_ms"] == 5
    assert stamps["press_to_visible_ms"] == 4.5 and "press_to_visible_ms" not in unknown
    logs["map"]["recent"][0]["paused"] = False
    for invalid in ("map,1,visible,200,7,10", "chart,1,visible,200,7,10", "chart,3,visible,200,7,10",
                    "chart,2,visible,0,7,10", "chart,2,visible,,7,nan", "chart,2,visible,200,10,7",
                    "chart,2,ambiguous,,,\nchart,2,missing,,,", "chart,0,missing,,,"):
        try:
            camera(invalid)
        except ValueError:
            pass
        else:
            raise AssertionError("accepted invalid camera sample")


def check(binary, package):
    link = Link(binary, package)
    try:
        # Check the second companion against the same target through two
        # viewports, with a margin above and then to the left of the picture.
        link.send("choose", 1)
        saved = link.pixels
        x, y = (484, 302) if package.stem == "valley" else (200, 320)
        for width, height, dx, dy in [(400, 425, 0, 100), (600, 225, 100, 0)]:
            link.send("choose", 0)
            assert link.pixels != saved
            link.send("pointer", 5, 5, width, height)
            assert not link.pixels
            link.send("pointer", x // 2 + dx, y // 2 + dy, width, height)
            assert link.pixels == saved
            link.send("pointer-up")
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
    check_timing()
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
