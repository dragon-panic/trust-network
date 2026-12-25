"""Connect the reviewed Wasm packages to the disposable Linux media installation."""
import argparse
from contextlib import contextmanager, ExitStack
import json
import os
from pathlib import Path
import runpy
import select
import shutil
import struct
import subprocess
import tempfile
from time import monotonic_ns

import playback as lab

GRAPHICS = lab.HERE.parent
PROGRAM = lab.ROOT / "target/graphics/release/programme"
FILES = {"image-png/1": {"photo.png"}, "video-webm/1": {"film.webm"},
         "audio-opus/1": {"interview.opus", "music.opus"}, "cue-opus/1": {"cue.opus"}}
RGB_BYTES = 8 + 3 * 960 * 720
PCM_BYTES = 8 * 48000 * 2


def elapsed(start):
    return (monotonic_ns() - start) // 1000


def compile_helpers(work):
    cc = ["cc", "-Wall", "-Wextra", "-Werror", "-O2"]
    subprocess.run([*cc, "-DTN_MEDIA", lab.HERE / "audio.c", lab.LINUX / "policy.c",
                    "-logg", "-lopus", "-lseccomp", "-o", work / "audio"], check=True)
    subprocess.run([*cc, lab.HERE / "sound.c", "-lSDL3", "-o", work / "sound"], check=True)


@contextmanager
def pipes(*args):
    with subprocess.Popen(args, env={}, cwd="/", bufsize=0, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE) as proc:
        try:
            yield proc
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.wait()


def read(proc):
    if not select.select([proc.stdout], [], [], 5)[0]:
        raise TimeoutError("missing report")
    line = proc.stdout.readline(65536)
    if not line.endswith(b"\n"):
        raise RuntimeError("missing line", proc.poll())
    return line.decode().strip()


def send(proc, data):
    data = memoryview(data)
    while data:
        data = data[proc.stdin.write(data):]


def command(proc, key, expected):
    send(proc, key)
    assert read(proc) == expected


def decode(program, args, data, marker):
    with pipes(program, *args) as decoder:
        assert select.select([decoder.stdout], [], [], 2)[0]
        assert decoder.stdout.read(4) == marker
        lab.confined(decoder.pid, os.getpid())
        output, error = decoder.communicate(data, timeout=5)
        if error or decoder.returncode:
            raise ValueError("bad media")
        return output


def photo(app, data):
    directory, pin, _ = app.active
    decoder = directory / "tn-decode"
    assert lab.digest(decoder.read_bytes()) == pin
    plane = decode(decoder, ["--png"], data, b"TNI1")
    assert len(plane) == RGB_BYTES
    width, height = struct.unpack_from("<II", plane)
    assert 1 <= width <= 960 and 1 <= height <= 720
    return plane[:8 + width * height * 3]


@contextmanager
def audio(work, data, cue):
    pcm = decode(work / "audio", [], data, b"TNA1")
    assert 0 < len(pcm) <= (9600 if cue else PCM_BYTES) and len(pcm) % 2 == 0 and any(pcm)
    with pipes("/usr/bin/prlimit", f"--as={lab.PROCESS_LIMIT}:{lab.PROCESS_LIMIT}",
               work / "sound") as sound:
        send(sound, struct.pack("<I", len(pcm)))
        send(sound, pcm)
        assert read(sound) == "READY"
        command(sound, b"u" if cue else b"m", "HALF" if cue else "MUTED")
        yield sound, lab.digest(pcm)
        send(sound, b"q")
        assert sound.wait(timeout=2) == 0


def asset(item, limit, cache):
    # Resolve only reviewed names after the independent decision for this slot.
    assert item["file"] in FILES[item["feature"]]
    if cache:
        send(cache, b"get\n")
        size, = struct.unpack("<I", cache.stdout.read(4))
        assert 0 < size <= limit
        data = bytearray(size)
        remaining = memoryview(data)
        while remaining:
            count = cache.stdout.readinto(remaining)
            if not count:
                raise EOFError("truncated media pin")
            remaining = remaining[count:]
    else:
        with (GRAPHICS / "assets" / item["file"]).open("rb") as stream:
            data = stream.read(limit + 1)
    assert 0 < len(data) <= limit and lab.digest(data) == item["sha256"]
    return data


@contextmanager
def preload(app, feature):
    # Reserve the full input bound and oversize probe before opening the file.
    # WebM retains a sealed copy. PNG seals one of two decoded RGB planes.
    encoded = (1 << 20) if feature in (lab.PROFILE, "image-png/1") else (128 << 10)
    extra = {lab.PROFILE: encoded, "image-png/1": 3 * RGB_BYTES}.get(feature, 2 * PCM_BYTES)
    buffers = encoded + 1 + extra
    required = 2 * lab.PROCESS_LIMIT + buffers
    available = app.limit
    try:
        app.limit = min(available, required - 1)
        with lab.refuses(MemoryError), app.grant(buffers):
            raise AssertionError("insufficient grant admitted")
        assert not app.reserved
        app.limit = min(available, required)
        with app.grant(buffers):
            assert app.reserved == required
            yield encoded
    finally:
        app.limit = available


def scenario(work, app, name, timings, pins=None):
    package = GRAPHICS / "fixtures" / (name + ".pkg")
    with pipes(work / "programme", pins or package, "--offline-loss" if pins else "--loss") as guest:
        cache = guest if pins else None
        description = json.loads(read(guest))
        assert description["package_sha256"] == lab.digest(package.read_bytes())
        media = description.pop("media")
        assert len(media) == 4 and {i["feature"] for i in media} == set(FILES)
        trace, shown = [], []

        @contextmanager
        def turn(slot, event, expected=0):
            message = json.loads(read(guest))
            assert message == dict(slot=slot, event=event, command=expected)
            trace.append([slot, event, expected])
            yield
            send(guest, b"ok\n")

        for slot, item in enumerate(media, 1):
            feature = item["feature"]
            film = feature == lab.PROFILE
            cue = feature == "cue-opus/1"
            image = feature == "image-png/1"
            timing = timings[feature] = {}
            record = dict(feature=feature, alternative=item["alternative"], captions=[])
            with turn(slot, 0, 1):
                if film:
                    app.require(feature)
            with ExitStack() as active:
                with turn(slot, 1, 2):
                    start = monotonic_ns()
                    limit = active.enter_context(preload(app, feature))
                    data = asset(item, limit, cache)
                    if film:
                        movie = active.enter_context(app.play_reserved(data))
                        ready = monotonic_ns()
                        movie.start()
                    elif image:
                        rgb = photo(app, data)
                        record["rgb"] = lab.digest(rgb[8:])
                        record["size"] = struct.unpack_from("<II", rgb)
                        window = active.enter_context(app.sealed(rgb, 1, 0, "rgb"))
                        assert read(window) == "READY"
                        ready = monotonic_ns()
                        command(window, b"g", "DISPLAYED")
                        del rgb
                    else:
                        sound, record["pcm"] = active.enter_context(audio(work, data, cue))
                        ready = monotonic_ns()
                        command(sound, b"g", "PLAYING")
                    timing.update(ready_to_play_us=elapsed(ready), grant_to_play_us=elapsed(start))
                    record["grant_bytes"] = app.reserved
                    del data
                    record["captions"].extend(c for c in item["captions"] if c["ms"] == 0)
                with turn(slot, 3):
                    if image:
                        send(window, b"q")
                        assert window.wait(timeout=2) == 0
                    elif cue:
                        command(sound, b"e", "ENDED")
                    elif film:
                        movie.pause()
                    else:
                        command(sound, b"c" + struct.pack("<I", 50), "DUE")
                        command(sound, b"p", "PAUSED")
                if not (image or cue):
                    with turn(slot, 4):
                        if film:
                            movie.resume()
                        else:
                            command(sound, b"u", "HALF")
                            command(sound, b"g", "PLAYING")
                    with turn(slot, 3):
                        second = 0
                        for caption in item["captions"]:
                            ms = caption["ms"]
                            if ms == 0:
                                continue
                            if film:
                                assert ms % 1000 == 0 and ms < 4000
                                while second * 1000 < ms:
                                    second += 1
                                    movie.expect(f"PLAYING {second}")
                            else:
                                command(sound, b"c" + struct.pack("<I", ms), "DUE")
                            record["captions"].append(caption)
                        if not film and not item["captions"]:
                            command(sound, b"c" + struct.pack("<I", 150), "DUE")
            with turn(slot, 5 if image or cue else 7):
                assert app.reserved == 0
            with turn(slot, 3, 255):
                shown.append(record)

        # A second request is denied for every slot. No asset is opened here.
        for slot in range(1, 5):
            with turn(slot, 0, 1):
                pass
            with turn(slot, 2):
                pass
        if name == "club":
            with turn(0, 8, 3):
                pass  # Only an explicit reservation can request a review.
        reference = json.loads((GRAPHICS / "browser/linux.json").read_bytes())[name]
        assert dict(**description, commands=trace) == reference
        compared = len(trace)

        # Keep this same guest alive across a real decoder crash. A replacement
        # session needs another decision and must reject the old handle.
        (slot, film), = ((i, item) for i, item in enumerate(media, 1)
                         if item["feature"] == lab.PROFILE)
        for retry in (False, True):
            with turn(slot, 0, 1):
                app.require(lab.PROFILE)
            with ExitStack() as active:
                with turn(slot, 1, 2):
                    limit = active.enter_context(preload(app, lab.PROFILE))
                    player = active.enter_context(app.play_reserved(asset(film, limit, cache)))
                    player.start()
                if retry:
                    with turn(slot, 3, 255):
                        pass
                with turn(slot, 3):
                    if not retry:
                        player.crash_decoder()
                        fault = player.events
            with turn(slot, 7 if retry else 6):
                assert app.reserved == 0 and app.player is None
        assert guest.wait(timeout=5) == 0 and not guest.stdout.read()
        return dict(**description, commands_checked=compared, presented=shown,
                    loss_trial=dict(commands=trace[compared:], crash=fault, retry=player.events))


def run(work, network):
    compile_helpers(work)
    shutil.copy(PROGRAM, work / "programme")
    helpers = [work / "programme", work / "audio", work / "sound"]

    def pins():
        return {path.name: lab.digest(path.read_bytes()) for path in helpers}

    before = pins()
    with lab.refuses(ValueError):
        decode(work / "audio", [], b"OggS", b"TNA1")
    times = []
    home = None
    if network:
        root = work / "publisher"
        root.mkdir()
        delivery = runpy.run_path(GRAPHICS / "distribution.py")["deliver"](root, "--playback")
        home = root / "jo"
        # Reopen after the supplier process exits, without any staging files.
        for path in home.iterdir():
            if path.is_file():
                path.unlink()
        (home / "details.json").write_text(json.dumps(delivery["delivery"]["jo"]))

    def scenarios(app, _film):
        measurements = {"river": {}, "club": {}}
        times.append(measurements)
        return {name: scenario(work, app, name, row, home if name == "river" else None)
                for name, row in measurements.items()}

    report = lab.run(work / "build", lab.network if network else None, scenarios)
    assert pins() == before and len(times) == 3
    # The comparison already required exact equality across all three runs.
    for stage, observations in zip(report["stages"].values(), times, strict=True):
        report["guests"] = stage.pop("guests")
        stage["timings"] = observations
    report["helpers"] = before
    if network:
        report["river_pins"] = delivery["games"]["jo"]["assets"]
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--network", action="store_true")
    with tempfile.TemporaryDirectory() as directory:
        print(json.dumps(run(Path(directory), parser.parse_args().network), indent=2))
