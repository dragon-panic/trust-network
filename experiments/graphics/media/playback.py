"""Disposable Linux media installation for reviewed fixtures. No guest selects a helper."""
from contextlib import contextmanager
from dataclasses import dataclass
import fcntl
from hashlib import sha256
import json
import os
from pathlib import Path
import runpy
import select
import shutil
import signal
import stat
import subprocess
import tempfile
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
LINUX = ROOT / "runtime/tn-app/linux"
MEDIA = LINUX / "media"
TARGET = ROOT / "target/graphics-media"
PROFILE = "video-webm/1"
PROCESS_LIMIT = 256 << 20
cargo = runpy.run_path(LINUX / "install.py")["cargo"]
decode = runpy.run_path(ROOT / "tests/application-runtime/media/verify.py")["decode"]


def digest(data):
    return sha256(data).hexdigest()


@dataclass(frozen=True)
class Reviewed:
    engine: str
    decoder: bytes
    presenter: bytes


def build(work):
    """Build each real decoder, then a matching, pinned test-device presenter."""
    # Make an instrumented copy of just the presenter workspace. Keep the
    # decoder builds and their process policy untouched.
    source = work / "media"
    shutil.copytree(MEDIA, source, ignore=shutil.ignore_patterns("target"))
    shutil.copyfile(LINUX / "policy.c", work / "policy.c")
    manifest = source / "Cargo.toml"
    manifest.write_text(manifest.read_text().replace("../../../../crates/", str(ROOT / "crates") + "/"))
    subprocess.run(["patch", "--batch", "-F0", "-p0", "-i", HERE / "observe.patch"],
                   cwd=source, check=True, stdout=subprocess.DEVNULL)
    result = []
    # The Cargo outputs have identical names in both builds.
    TARGET.mkdir(parents=True, exist_ok=True)
    with (TARGET / "build.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        for engine, flags in [("dav1d", []), ("rav1d-safe", ["--features", "compare"])]:
            cargo(TARGET, MEDIA, "--bin", "tn-decode", *flags)
            decoder = (TARGET / "release/tn-decode").read_bytes()
            cargo(TARGET, source, "--bin", "tn-present", "--features", "headless",
                  pins={"TN_DECODER_SHA256": digest(decoder)})
            result.append(Reviewed(engine, decoder, (TARGET / "release/tn-present").read_bytes()))
    return result


def status(pid):
    fields = Path(f"/proc/{pid}/status").read_text().splitlines()
    return {key: int(value.split()[0], 16 if key == "CapEff" else 10)
            for key, value in (row.split(":", 1) for row in fields)
            if key in ("NoNewPrivs", "CapEff", "Seccomp_filters", "VmHWM")}


def confined(pid, parent):
    info = status(pid)
    if (info["CapEff"] or not info["NoNewPrivs"] or os.getsid(pid) != pid
            or info["Seccomp_filters"] != 1 + status(parent)["Seccomp_filters"]):
        raise RuntimeError("decoder confinement missing")


class Player:
    def __init__(self, child, seek):
        self.child = child
        self.seek = seek
        self.events = []
        self.expect("READY")
        decoder, = Path(f"/proc/{child.pid}/task/{child.pid}/children").read_text().split()
        self.decoder = int(decoder)
        confined(self.decoder, child.pid)

    def expect(self, event):
        if not select.select([self.child.stdout], [], [], 4)[0]:
            raise TimeoutError(event)
        line = self.child.stdout.readline(64).decode().strip()
        if line != event:
            raise RuntimeError(f"expected {event}, received {line!r}")
        self.events.append(line)

    def start(self):
        self.child.stdin.write(b"g")
        self.expect(f"PLAYING {self.seek}")

    def pause(self):
        self.child.stdin.write(b"p")
        self.expect(f"PAUSED {self.seek}")

    def resume(self):
        self.child.stdin.write(b"r")
        self.expect(f"PLAYING {self.seek}")

    def crash_decoder(self):
        descriptor = os.pidfd_open(self.decoder)
        try:
            signal.pidfd_send_signal(descriptor, signal.SIGKILL)
        finally:
            os.close(descriptor)
        self.expect("FAILED")
        assert self.child.wait(timeout=2) == 1

    def stop(self):
        if self.child.poll() is None:
            descriptor = os.pidfd_open(self.child.pid)
            try:
                self.child.stdin.write(b"q")
                if not select.select([descriptor], [], [], 2)[0]:
                    raise TimeoutError("presenter did not stop")
            finally:
                os.close(descriptor)
            if self.child.wait() != 0:
                raise RuntimeError("presenter failed on stop")
            self.events.append("STOPPED")
        if Path(f"/proc/{self.decoder}").exists():
            raise RuntimeError("decoder survived stop")


class Installation:
    """One local installation and one active playback grant in this trial."""

    def __init__(self, root):
        self.root = root
        self.withdrawn = set()
        self.active = self.player = None
        self.reserved = 0
        self.limit = 2 * PROCESS_LIMIT + (64 << 20)

    def select(self, reviewed, delivered, *, approved):
        identity = digest(reviewed.decoder)
        if (not approved or identity in self.withdrawn or digest(delivered) != identity
                or self.reserved):
            raise PermissionError("decoder change refused")
        # A separate stage per decision. Never overwrite the working pair.
        directory = Path(tempfile.mkdtemp(dir=self.root))
        for name, data in [("tn-decode", delivered), ("tn-present", reviewed.presenter)]:
            path = directory / name
            path.write_bytes(data)
            path.chmod(0o500)
        self.active = (directory, identity, digest(reviewed.presenter))

    def withdraw(self):
        _, identity, _ = self.active
        self.withdrawn.add(identity)
        self.active = None
        if self.player:
            self.player.stop()

    def require(self, profile):
        if not self.active or profile != PROFILE:
            raise ValueError("No approved decoder for this format")

    @contextmanager
    def play(self, film, seconds=4, seek=0):
        # The standalone probe already has a film of known length.
        with self.grant(2 * len(film)), self.play_reserved(film, seconds, seek) as player:
            yield player

    @contextmanager
    def play_reserved(self, film, seconds=4, seek=0):
        self.require(PROFILE)
        with self.sealed(film, seconds, seek, "sealed") as child:
            self.player = Player(child, seek)
            yield self.player
            self.player.stop()

    @contextmanager
    def grant(self, buffers):
        # Reserve both address-space limits before starting either helper.
        # Decoder and presenter queues live inside those limits.
        charge = 2 * PROCESS_LIMIT + buffers
        if self.reserved or buffers <= 0 or charge > self.limit:
            raise MemoryError("playback exceeds the application grant")
        self.reserved = charge
        try:
            yield
        finally:
            self.reserved = 0
            self.player = None

    @contextmanager
    def sealed(self, film, seconds, seek, mode):
        if mode not in ("sealed", "rgb") or self.active is None:
            raise ValueError("no approved presenter")
        if not 0 <= seek < seconds <= 40 or not 0 < len(film) <= 64 << 20:
            raise ValueError("outside reviewed profile")
        # Both the host source and its sealed copy are live during playback.
        if self.reserved < 2 * PROCESS_LIMIT + 2 * len(film):
            raise MemoryError("missing grant for sealed stream")
        directory, _, pin = self.active
        presenter = directory / "tn-present"
        # Execute the same checked descriptor even across a sibling rename.
        with (os.fdopen(os.open(presenter, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK), "rb") as image,
              os.fdopen(os.memfd_create("film", os.MFD_ALLOW_SEALING), "wb") as stream):
            info = os.fstat(image.fileno())
            if (not stat.S_ISREG(info.st_mode) or info.st_size > 128 << 20
                    or digest(image.read()) != pin):
                raise PermissionError("presenter changed")
            stream.write(film)
            stream.flush()
            fcntl.fcntl(stream, fcntl.F_ADD_SEALS, fcntl.F_SEAL_WRITE | fcntl.F_SEAL_GROW |
                         fcntl.F_SEAL_SHRINK | fcntl.F_SEAL_SEAL)
            args = ["/usr/bin/prlimit", f"--as={PROCESS_LIMIT}:{PROCESS_LIMIT}",
                    f"/proc/self/fd/{image.fileno()}",
                    f"{os.getpid()}/{stream.fileno()}", str(seconds), str(seek), mode]
            with subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                  stderr=subprocess.PIPE, bufsize=0, cwd="/", env={},
                                  pass_fds=(image.fileno(),)) as child:
                try:
                    yield child
                finally:
                    if child.poll() is None:
                        child.kill()
                        child.wait()


def network(data):
    """Transport reviewed bytes through the separate offline delivery trial."""
    with tempfile.TemporaryDirectory() as tmp:
        source, output = Path(tmp) / "original", Path(tmp) / "received"
        source.write_bytes(data)
        response = subprocess.check_output([
            "cargo", "run", "--quiet", "--manifest-path", "experiments/graphics/delivery/Cargo.toml",
            "--offline", "--locked", "--target-dir", "target/graphics-delivery", "--",
            "--extension", source, output], cwd=ROOT, timeout=600)
        receipt = json.loads(response)
        if receipt["sha256"] != digest(data) or receipt["size"] != len(data):
            raise ValueError("delivery receipt does not match reviewed decoder")
        if output.stat().st_mode & 0o111:
            raise PermissionError("delivery granted execute permission")
        return output.read_bytes(), receipt


def fixture(root):
    directory = root / "film"
    subprocess.run(["sh", ROOT / "tests/media/short.sh", directory], check=True)
    return (directory / "film.webm").read_bytes()


def measure(app, film, on_start=None):
    started = time.monotonic_ns()
    with app.play(film) as player:
        ready = time.monotonic_ns()
        player.start()
        playing = time.monotonic_ns()
        decoder_peak = status(player.decoder)["VmHWM"]
        if on_start:
            on_start()
        for second in range(1, 4):
            player.expect(f"PLAYING {second}")
        presenter_peak = status(player.child.pid)["VmHWM"]
        player.expect("ENDED")
        assert player.child.wait(timeout=2) == 0
        video, audio, empty, lag, frames, queued = map(int, player.child.stderr.read(256).split())
        assert frames == 100 and video <= audio
        return dict(spawn_to_ready_us=(ready - started) // 1000,
                    go_to_report_us=(playing - ready) // 1000, first_picture_us=video,
                    audio_resume_us=audio, empty_refills=empty, frames=frames,
                    peak_audio_queue_ms=round(queued / 96, 3),
                    max_picture_lag_ms=round(lag / 96, 3), dropped=100 - frames,
                    decoder_peak_kib_at_start=decoder_peak, presenter_peak_kib_at_3s=presenter_peak,
                    grant_bytes=app.reserved)


def exercise(app, film):
    with app.play(film, seek=2) as player:
        player.start()
        player.pause()
        assert not select.select([player.child.stdout], [], [], .1)[0]
        player.resume()
        start = time.monotonic_ns()
        player.stop()
        stop_us = (time.monotonic_ns() - start) // 1000
    with app.play(film) as fault:
        fault.start()
        fault.crash_decoder()
    with app.play(film) as closed:
        closed.start()
        closed.child.stdin.write(b"w")
        closed.expect("CLOSED")
        assert closed.child.wait(timeout=2) == 0
    with app.play(film.replace(b"V_AV1", b"V_VP9")) as malformed:
        malformed.child.stdin.write(b"g")
        malformed.expect("FAILED")
        assert malformed.child.wait(timeout=2) == 1
    # A fresh session must remain cancellable after a decoder dies.
    with app.play(film) as fresh:
        fresh.start()
    assert app.reserved == 0
    return dict(stop_us=stop_us, controls=player.events, crash=fault.events,
                window_loss=closed.events, malformed=malformed.events, recovery=fresh.events)


@contextmanager
def refuses(error):
    try:
        yield
    except error:
        return
    raise AssertionError(f"missing {error.__name__}")


def changed_siblings(work, stock, alternative, film):
    """A different reviewed executable still needs its own installation decision."""
    probe = Installation(work)
    probe.select(stock, stock.decoder, approved=True)
    directory, _, _ = probe.active
    for name, data, error in [("tn-decode", alternative.decoder, RuntimeError),
                              ("tn-present", alternative.presenter, PermissionError)]:
        replacement = directory / "replacement"
        replacement.write_bytes(data)
        replacement.chmod(0o500)
        replacement.replace(directory / name)
        with refuses(error):
            with probe.play(film):
                raise AssertionError("substituted helper started")
        assert probe.reserved == 0 and probe.player is None


def run(work, deliver=None, scenarios=None):
    """The optional callback runs the same signed guests at each installation."""
    if not __debug__:
        raise RuntimeError("run the experiment with Python assertions enabled")
    work = Path(work).resolve()
    work.mkdir(parents=True, exist_ok=True)
    stock, alternative = build(work)
    assert stock.decoder != alternative.decoder
    film = fixture(work)
    app = Installation(work)
    report = dict(film_sha256=digest(film), film_bytes=len(film), stages={},
                  delivery="local" if deliver is None else "external")
    changed_siblings(work, stock, alternative, film)
    app.select(stock, stock.decoder, approved=True)

    def stage(name):
        directory, decoder, presenter = app.active
        for binary, pin in [("tn-present", presenter), ("tn-decode", decoder)]:
            assert digest((directory / binary).read_bytes()) == pin
        with refuses(ValueError):
            app.require("unknown/1")
        limit = app.limit
        app.limit = 2 * PROCESS_LIMIT + 2 * len(film) - 1
        with refuses(MemoryError), app.play(film):
            raise AssertionError("admitted over budget")
        # Also guard callers that supplied their own, undersized reservation.
        with refuses(MemoryError), app.grant(2 * len(film) - 1), app.play_reserved(film):
            raise AssertionError("sealed without a complete grant")
        assert app.reserved == 0 and app.player is None
        app.limit += 1
        decoded = decode(directory / "tn-decode", film, 0, 100)
        playback = measure(app, film)
        app.limit = limit
        actions = exercise(app, film)
        guests = scenarios(app, film) if scenarios else None
        assert app.reserved == 0 and app.player is None
        for binary, pin in [("tn-present", presenter), ("tn-decode", decoder)]:
            assert digest((directory / binary).read_bytes()) == pin
        report["stages"][name] = dict(decoder=decoder, presenter=presenter, decode=decoded,
                                      playback=playback, actions=actions, guests=guests)
        return (decoded["video"], decoded["audio"],
                {k: v for k, v in actions.items() if k != "stop_us"}, guests)

    baseline = stage(stock.engine)
    original = app.active
    received = deliver(alternative.decoder) if deliver else alternative.decoder
    if isinstance(received, tuple):
        received, report["delivery"] = received
    with refuses(PermissionError):
        app.select(alternative, received, approved=False)
    with refuses(PermissionError):
        app.select(alternative, received[:-1], approved=True)
    assert app.active == original
    app.select(alternative, received, approved=True)
    assert stage(alternative.engine) == baseline
    with app.play(film) as live:
        live.start()
        app.withdraw()
        assert live.events[-1] == "STOPPED"
    with refuses(ValueError):
        app.require(PROFILE)
    with refuses(PermissionError):
        app.select(alternative, received, approved=True)
    app.select(stock, stock.decoder, approved=True)
    assert stage("rollback") == baseline
    return report


if __name__ == "__main__":
    import argparse
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--network", action="store_true", help="use the offline IDS and Archive trial")
    args = cli.parse_args()
    with tempfile.TemporaryDirectory() as directory:
        print(json.dumps(run(directory, deliver=network if args.network else None), indent=2))
