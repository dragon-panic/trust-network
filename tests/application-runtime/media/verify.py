"""Compare trusted WebM fixtures with FFmpeg. Never pass a downloaded film here."""
from pathlib import Path
import hashlib
import json
import os
import resource
import struct
import subprocess
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
TARGET = ROOT / "target/tn-media"


def run(*args):
    return subprocess.check_output(args, cwd=ROOT)


def frames(data, length, start, count):
    assert len(data) == count * (4 + length), (length, len(data), count)
    digest = hashlib.sha256()
    for i in range(count):
        offset = i * (length + 4)
        assert struct.unpack_from("<I", data, offset)[0] == start + i * 40
        digest.update(data[offset + 4:offset + 4 + length])
    return digest.hexdigest()


def decode(binary, stream, start, count):
    before = resource.getrusage(resource.RUSAGE_CHILDREN)
    begin = time.monotonic()
    with subprocess.Popen([binary], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE, env={}, cwd="/") as child:
        try:
            assert child.stdout.read(4) == b"TND1"
            fields = Path(f"/proc/{child.pid}/status").read_text().splitlines()
            status = dict(line.split(":", 1) for line in fields)
            assert os.getsid(child.pid) == child.pid and int(status["Threads"]) == 1
            assert int(status["NoNewPrivs"]) and int(status["CapEff"], 16) == 0
            parent = Path("/proc/self/status").read_text().splitlines()
            assert int(status["Seccomp_filters"]) == 1 + int(dict(
                line.split(":", 1) for line in parent)["Seccomp_filters"])
            assert int(status["VmSize"].split()[0]) < 256 * 1024
            out, pcm = child.communicate(stream, timeout=20)
        finally:
            child.kill()
    assert child.returncode == 0, (child.returncode, len(out), len(pcm))
    duration = time.monotonic() - begin
    after = resource.getrusage(resource.RUSAGE_CHILDREN)
    cpu = after.ru_utime + after.ru_stime - before.ru_utime - before.ru_stime
    return dict(video=frames(out, 86400, start, count), audio=frames(pcm, 3840, start, count),
                elapsed_s=round(duration, 4), cpu_s=round(cpu, 4), fps=round(count / duration, 1),
                startup_kib=int(status["VmRSS"].split()[0]))


def reference(stream, start, count):
    args = ["ffmpeg", "-nostdin", "-v", "error", "-c:v", "libdav1d", "-c:a", "libopus",
            "-i", "pipe:0"]
    video = subprocess.check_output([*args, "-map", "0:v", "-fps_mode", "passthrough",
                                     "-f", "rawvideo", "-"], input=stream)
    audio = subprocess.check_output([*args, "-map", "0:a", "-f", "s16le", "-"], input=stream)
    if start:
        audio = bytes(960 * 2) + audio
    assert len(video) == count * 86400 and len(audio) == count * 3840, (len(video), len(audio))
    return hashlib.sha256(video).hexdigest(), hashlib.sha256(audio).hexdigest()


def check(name, stream, start, count, programs):
    video, audio = reference(stream, start, count)
    record = dict(bytes=len(stream), frames=count, samples=count * 1920,
                  first_ms=start, video_sha256=video, audio_sha256=audio)
    for engine, binary in programs.items():
        stats = decode(binary, stream, start, count)
        assert stats.pop("video") == video, (name, engine, "video")
        assert stats.pop("audio") == audio, (name, engine, "audio")
        record[engine] = stats
    print(name, count, "frames match FFmpeg including sound", file=sys.stderr)
    return record


def malformed(binary, film):
    for data in (b"", b"\0", film[:-1], film + b"!", film.replace(b"V_AV1", b"V_VP9"),
                 film.replace(b"OpusHead", b"OpusFail"), film.replace(b"\xe7\x81\x07",
                 b"\xe7\x81\x08", 1), b"\x1a\x45\xdf\xa3\x01" + b"\xfe" * 7):
        assert data != film
        result = subprocess.run([binary], input=data, capture_output=True, timeout=5)
        assert result.returncode == 1 and result.stdout.startswith(b"TND1")
        probe = subprocess.run([binary, "--duration"], input=data, capture_output=True, timeout=5)
        assert probe.returncode == 1 and probe.stdout == b"TNL1"
    with open("/dev/null", "rb") as invalid:
        result = subprocess.run([binary], stdin=invalid, capture_output=True, timeout=5)
        assert result.returncode and not result.stdout


def main():
    programs = {"dav1d": TARGET / "release/tn-decode",
                "rav1d_safe": TARGET / "compare/release/tn-decode"}
    result = dict(machine=run("uname", "-mr").decode().strip(),
                  cpu=next(line.split(": ", 1)[1] for line in Path("/proc/cpuinfo").read_text()
                           .splitlines() if line.startswith("model name")),
                  rustc=run("rustc", "-V").decode().strip(),
                  libraries={lib: run("pkg-config", "--modversion", lib).decode().strip()
                             for lib in ["dav1d", "opus", "libseccomp"]},
                  ffmpeg=run("ffmpeg", "-version").decode().splitlines()[0],
                  executable_bytes={name: path.stat().st_size for name, path in programs.items()})
    with tempfile.TemporaryDirectory() as temp:
        for name, script, count in [("short", "short.sh", 100),
                                    ("long", "indexed.sh", 1000)]:
            directory = Path(temp) / name
            begin = time.monotonic()
            run("sh", ROOT / "tests/media" / script, directory)
            elapsed = time.monotonic() - begin
            film = (directory / "film.webm").read_bytes()
            for binary in programs.values():
                probe = subprocess.run([binary, "--duration"], input=film, capture_output=True,
                                       timeout=5, check=True)
                assert probe.stdout == b"TNL1" + bytes([count // 25]) and not probe.stderr
            result[name] = check(name, film, 0, count, programs)
            result[name]["encode_s"] = round(elapsed, 4)
            if name == "short":
                for binary in programs.values():
                    malformed(binary, film)
            else:
                init = (directory / "init.webm").read_bytes()
                cuts = sorted(directory.glob("cut-*.webm"))
                tail = b"".join(cut.read_bytes()[len(init):] for cut in cuts[5:])
                assert film.endswith(tail)
                result["cold"] = check("cold", init + tail, 10000, 750, programs)
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
