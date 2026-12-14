"""Prepare WebM cuts from a trusted local film or a reproducible test source."""
import argparse
from pathlib import Path
import subprocess
import sys


def elements(data):
    """Walk the definite-length EBML elements written by FFmpeg to a seekable file."""
    offset = 0
    while offset < len(data):
        start = offset
        offset += 9 - data[start].bit_length()
        tag = int.from_bytes(data[start:offset], "big")
        width = 9 - data[offset].bit_length()
        size = int.from_bytes(data[offset:offset+width], "big") & ((1 << (7 * width)) - 1)
        offset += width
        end = offset + size
        if end > len(data):
            raise ValueError("incomplete FFmpeg output")
        yield tag, data[start:end], data[offset:end]
        offset = end


def fragments(data):
    # Keep one streaming header. Per-file seek tables and duration would describe
    # only the first cut and become wrong on resume or when starting at a seek.
    (_, ebml, _), (tag, _, segment) = elements(data)
    if tag != 0x18538067:
        raise ValueError("missing Segment")
    info = tracks = None
    clusters = []
    for tag, raw, payload in elements(segment):
        if tag == 0x1549A966:
            fields = b"".join(field for key, field, _ in elements(payload) if key != 0x4489)
            info = raw[:4] + (0x4000 + len(fields)).to_bytes(2, "big") + fields
        elif tag == 0x1654AE6B:
            tracks = raw
        elif tag == 0x1F43B675:
            clusters.append(raw)
    if not info or not tracks or not clusters:
        raise ValueError("missing WebM initialization or clusters")
    return ebml + bytes.fromhex("18538067ff") + info + tracks, b"".join(clusters)


def fixture(root, size, fps, seconds, count, bitrate, audio):
    root.mkdir()
    # Grain exercises multiple paid blocks even at tiny test resolutions.
    source = f"testsrc2=size={size}:rate={fps}"
    if fps == 25:
        source += ",noise=alls=18:allf=t"
    subprocess.run([
        "ffmpeg", "-v", "error", "-nostdin", "-f", "lavfi", "-i", source,
        "-f", "lavfi", "-i", "sine=frequency=440:sample_rate=48000",
        "-t", str(seconds * count), "-bitexact", "-c:v", "libaom-av1", "-cpu-used", "8",
        "-threads", "1", "-g", str(fps * seconds), "-lag-in-frames", "0", "-usage", "realtime",
        "-pix_fmt", "yuv420p", "-b:v", bitrate, "-minrate", bitrate, "-maxrate", bitrate,
        "-bufsize", bitrate, "-c:a", "libopus", "-b:a", audio, "-f", "segment",
        "-segment_time", str(seconds), "cut-%02d.webm",
    ], cwd=root, check=True)
    assemble(root, fps, count, seconds)


def prepare(source, root):
    """Encode the first picture and sound tracks on one timeline with two-second cuts."""
    source = source.resolve(strict=True)
    if not source.is_file():
        raise ValueError("expected a local film")
    root.mkdir()
    subprocess.run([
        "ffmpeg", "-v", "error", "-nostdin", "-protocol_whitelist", "file", "-i", str(source),
        "-map", "0:v:0", "-map", "0:a:0", "-map_metadata", "-1", "-map_chapters", "-1",
        "-vf", "fps=25", "-c:v", "libaom-av1", "-cpu-used", "8", "-g", "50",
        "-lag-in-frames", "0", "-force_key_frames", "expr:gte(t,n_forced*2)",
        "-pix_fmt", "yuv420p", "-crf", "32", "-b:v", "0", "-c:a", "libopus",
        "-ac", "2", "-ar", "48000", "-b:a", "96k", "-f", "segment", "-segment_time", "2",
        "cut-%03d.webm",
    ], cwd=root, check=True)
    assemble(root, 25)


def assemble(root, fps, count=None, seconds=None):
    cuts = sorted(root.glob("cut-*.webm"))
    if not 1 <= len(cuts) <= 512 or (count is not None and len(cuts) != count):
        raise ValueError("unexpected segment count")
    playlist = ["#EXTM3U", "#EXT-X-INDEPENDENT-SEGMENTS"]
    with (root / "film.webm").open("wb") as film:
        for i, cut in enumerate(cuts):
            if cut.stat().st_size > 16 * 1024**2:
                raise ValueError(f"{cut} exceeds the cut limit")
            header, clusters = fragments(cut.read_bytes())
            if i == 0:
                init = header
                (root / "init.webm").write_bytes(init)
                film.write(init)
            cut.write_bytes(init + clusters)
            film.write(clusters)
            duration = seconds
            if duration is None:
                # Use the decoded video clock. Container duration can include Opus pre-roll.
                frames = int(subprocess.check_output([
                    "ffprobe", "-v", "error", "-select_streams", "v:0", "-count_frames",
                    "-show_entries", "stream=nb_read_frames", "-of", "csv=p=0", cut,
                ]))
                if frames <= 0:
                    raise ValueError(f"no frames in {cut}")
                duration = frames / fps
            playlist.extend([f"#EXTINF:{duration},", cut.name])
    (root / "film.m3u8").write_text("\n".join([*playlist, "#EXT-X-ENDLIST", ""]))


if __name__ == "__main__":
    if sys.argv[1:2] == ["--fixture"]:
        _, _, directory, size, fps, seconds, count, bitrate, audio = sys.argv
        fixture(Path(directory), size, int(fps), int(seconds), int(count), bitrate, audio)
    else:
        parser = argparse.ArgumentParser(description=__doc__)
        parser.add_argument("source", type=Path, help="trusted local film with video and audio")
        parser.add_argument("output", type=Path, help="new output directory")
        args = parser.parse_args()
        prepare(args.source, args.output)
