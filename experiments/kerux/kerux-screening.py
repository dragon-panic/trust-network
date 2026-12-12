"""Measure a paced, decoded ten-minute programme and a second member's seeks."""
import argparse
import concurrent.futures
import json
import os
from pathlib import Path
import re
import statistics
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[2]
RELEASE = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")).resolve() / "release"
FRAME = re.compile(r"\bn:\s*(\d+)\s+pts:\s*-?\d+\s+pts_time:\s*(-?[\d.]+)")


def run(work, delay, paced=True):
    work.mkdir(parents=True, exist_ok=True)
    kerux = RELEASE / "kerux"
    share = RELEASE / "trust-share"
    village = work / "village"
    source = work / "source"
    edition = work / "edition"
    attachment = village / "attachment.json"

    def command(*args):
        return subprocess.check_output(args, text=True).strip()

    if not source.exists():
        command("sh", ROOT / "experiments/kerux/kerux-programme.sh", source)
    command(share, "init", village)
    command(kerux, "publish", village, source / "film.m3u8", "Ten minute screening", edition)
    for viewer in ["reader", "observer"]:
        command(kerux, "admit", village, edition, viewer, "--bytes", "16000000", work / viewer)

    def screen(viewer, selection, realtime):
        peer = [sys.executable, ROOT / "experiments/kerux/kerux-link.py", "--delay-ms", str(delay),
                attachment, share, "serve", village, "--measure-archive"]
        args = [kerux, "play", "--measure", *selection, edition, work / viewer, work / (viewer + "-receipts"),
                attachment, village / "wallets" / (viewer + ".json"), "--", *peer]
        decode = ["ffmpeg", "-nostdin", "-hide_banner", "-nostats", "-loglevel", "info", "-xerror",
                  "-probesize", "32768", "-analyzeduration", "300000", "-threads", "1"]
        if realtime:
            decode += ["-readrate", "1"]
        decode += ["-i", "pipe:0", "-map", "0:v:0", "-map", "0:a:0", "-vf", "showinfo",
                   "-threads", "1", "-f", "null", "-"]
        start = time.monotonic()
        first = None
        previous = None
        gaps = []
        frames = 0
        # The player's measurement array can exceed a pipe buffer on longer runs.
        with (work / (viewer + "-stats.json")).open("w+") as stats, subprocess.Popen(
                args, stdout=subprocess.PIPE, stderr=stats) as player, subprocess.Popen(
                decode, stdin=player.stdout, stderr=subprocess.PIPE, text=True) as decoder:
            player.stdout.close()
            log = []
            for line in decoder.stderr:
                parsed = FRAME.search(line)
                if parsed:
                    elapsed = time.monotonic() - start
                    pts = float(parsed[2])
                    if first is None:
                        first = elapsed
                    if previous is not None:
                        extra = (elapsed - previous[0]) - (pts - previous[1])
                        if extra > 0.35:
                            gaps.append(extra)
                    previous = elapsed, pts
                    frames += 1
                elif len(log) < 100:
                    log.append(line)
            if decoder.wait() or player.wait():
                stats.seek(0)
                raise RuntimeError("".join(log) + stats.read())
            stats.seek(0)
            result = json.load(stats)
        if first is None or frames != round(result["duration_us"] * 5 / 1_000_000):
            raise RuntimeError(f"incomplete video decode: {frames} frames")
        return dict(first_frame_s=first, elapsed_s=time.monotonic() - start, decoded_frames=frames,
                    stall_count=len(gaps), stall_s=sum(gaps), **result)

    seeks = []
    with concurrent.futures.ThreadPoolExecutor(max_workers=1) as pool:
        feature = pool.submit(screen, "reader", [], paced)
        clock = time.monotonic()
        # Each seek uses a fresh introduction and decoder. The repeated index keeps
        # the first manifest decision and following media reads comparable.
        for offset, segment in ([(2, 40), (30, 12), (300, 40), (580, 40)] if paced else [(0.3, 40)]):
            time.sleep(max(0, offset - (time.monotonic() - clock)))
            if feature.done():
                feature.result()
                raise RuntimeError("main screening ended before concurrent seek")
            seeks.append(dict(segment=segment, **screen("observer", ["--start", str(segment), "--count", "1"], False)))
        programme = feature.result()
    raw = dict(added_rtt_ms=delay, paced=paced, programme=programme, seeks=seeks)
    (work / "measurements.json").write_text(json.dumps(raw, indent=2) + "\n")
    if programme["duration_us"] != 600_000_000:
        raise RuntimeError("unexpected programme duration")
    print(json.dumps(dict(rtt_ms=delay, paced=paced, programme={k: v for k, v in programme.items() if k != "decisions"},
                          seek_first_frame_s=[s["first_frame_s"] for s in seeks],
                          seek_ciphertext_bytes=[s["ciphertext_bytes"] for s in seeks],
                          seek_manifest_decisions=[s["decisions"][0] for s in seeks],
                          median_archive_decision_us=statistics.median(d["decision_us"] for d in programme["decisions"])),
                     indent=2))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("work", type=Path, help="new experiment directory")
    parser.add_argument("--delay-ms", type=float, default=80)
    parser.add_argument("--unpaced", action="store_true", help="quick fixture check")
    args = parser.parse_args()
    run(args.work.resolve(), args.delay_ms, not args.unpaced)
