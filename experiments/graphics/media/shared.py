"""Let a synthetic editor take the map texture while the pinned film plays."""
import argparse
import json
from pathlib import Path
import runpy
import select
import signal
import subprocess
import tempfile
import time

from guests import GRAPHICS, command, elapsed, pipes, read, send
import playback as lab

TARGET = lab.ROOT / "target/graphics"


def choice(labels):
    for n, label in enumerate(labels, 1):
        print(f"  [{n}] {label}")
    while True:
        answer = input("Your choice > ").strip()
        if answer in [str(i + 1) for i in range(len(labels))]:
            return answer.encode()


def offer(proc, choose):
    while True:
        status = json.loads(read(proc))
        assert status["needed"] == status["picture"] == 800 * 450 * 4
        answer = b"1"
        if choose:
            print(f"\nRiver (River Studio) and Cut Room ({status['publisher']})")
            print(f"The film export needs {status['needed']:,} bytes for one frame.")
            print(f"River’s map picture takes all {status['picture']:,} bytes.")
            print("You can keep your watermill selected and the film playing.")
            answer = choice([
                "Lend the picture’s space to the editor now. The game pauses and redraws "
                "when the export finishes.",
                "Keep the picture ready. The export waits.",
                "Cancel the export and keep playing.",
            ])
        send(proc, answer)
        if answer == b"1":
            return True
        if answer == b"3":
            assert read(proc) == "cancelled" and proc.wait(timeout=5) == 0
            print("Export cancelled. The mill is turning and your save is unchanged.")
            return False
        print("The export is still waiting. The map is ready. You can change your choice.")


def transfer(proc, app, pins):
    assert read(proc) == "film?"
    app.require(lab.PROFILE)
    send(proc, b"g")
    report = json.loads(read(proc))
    size, chunk = report["film_bytes"], report["chunk_bytes"]
    assert 0 < size <= 1 << 20 and chunk == 64 << 10
    app.limit = report["media_bytes"]
    assert app.limit == 2 * lab.PROCESS_LIMIT + 2 * size
    film = bytearray(size)
    for offset in range(0, size, chunk):
        data = memoryview(film)[offset:offset + chunk]
        while data:
            assert select.select([proc.stdout], [], [], 5)[0]
            count = proc.stdout.readinto(data)
            if not count:
                raise EOFError("truncated film")
            data = data[count:]
        send(proc, b"c")
    assert read(proc) == "ready"
    assert lab.digest(film) == pins["media/film.webm"]
    return film, report


def replay(stock, reviewed, home, expected, publisher, *, lose_game=False, choose=False):
    app = lab.Installation(stock)
    app.select(reviewed, reviewed.decoder, approved=True)
    with pipes(TARGET / "release/shared-media", home, publisher) as proc:
        if not offer(proc, choose):
            return None
        film, report = transfer(proc, app, expected["assets"])

        def edit():
            start = time.monotonic_ns()
            command(proc, b"p", "editing")
            report["editor_admission_us"] = elapsed(start)
            time.sleep(.25)  # Hold the slot across several audio refills.
            start = time.monotonic_ns()
            command(proc, b"r", "restored")
            report["return_and_repaint_us"] = elapsed(start)

        if lose_game:
            with app.play(film) as player:
                player.start()
                command(proc, b"p", "editing")
                start = time.monotonic_ns()
                proc.kill()
                assert proc.wait(timeout=2) == -signal.SIGKILL
                player.stop()
            assert app.reserved == 0 and app.player is None
            return dict(stop_after_loss_us=elapsed(start), events=player.events)

        report["playback"] = lab.measure(app, film, on_start=edit)
        assert app.reserved == 0 and app.player is None
        command(proc, b"e", "resume?")
        answer = b"1"
        if choose:
            print("The export is done.")
            answer = choice(["Resume River now.", "Leave it paused with the watermill selected."])
        send(proc, answer)
        recovered = json.loads(read(proc))
        assert proc.wait(timeout=5) == 0
        assert recovered["pins"] == expected["assets"]
        assert recovered["pixels"] == expected["installed"]["pixels"]
        state = expected["installed"]["world"].copy()
        state[3] = int(answer == b"2")
        assert recovered["state"] == state
        if choose:
            print("River resumed." if answer == b"1" else "River stayed paused.")
            print("The same watermill is selected. The map, your save and all offline packs match.")
        return {**report, **recovered}


def run(work, choose):
    if not __debug__:
        raise RuntimeError("enable Python assertions")
    subprocess.run(["cargo", "build", "--locked", "--offline", "--release", "--manifest-path",
                    GRAPHICS / "Cargo.toml", "--target-dir", TARGET, "--features", "app-runtime",
                    "--bin", "shared-media"], check=True)
    root = work / "publisher"
    root.mkdir()
    delivery = runpy.run_path(GRAPHICS / "distribution.py")["deliver"](root, "--playback")
    home = root / "jo"
    for path in home.iterdir():
        if path.is_file():
            path.unlink()
    (home / "details.json").write_text(json.dumps(delivery["delivery"]["jo"]))
    stock = work / "installation"
    stock.mkdir()
    reviewed, _ = lab.build(stock)
    expected = delivery["games"]["jo"]
    if choose:
        print("Two short trials with a simulated editor, a four-second film on virtual devices "
              "and a temporary game save. The publisher names are examples.")
        for publisher in ("different", "same"):
            replay(stock, reviewed, home, expected, publisher, choose=True)
        print("Both trials ended. The temporary installation will be removed.")
        return None
    loss = replay(stock, reviewed, home, expected, "different", lose_game=True)
    recovery = replay(stock, reviewed, home, expected, "same")
    return dict(decoder=reviewed.engine, loss=loss, recovery=recovery)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--choose", action="store_true", help="decide when to lend the picture space")
    with tempfile.TemporaryDirectory() as directory:
        report = run(Path(directory), cli.parse_args().choose)
        if report:
            print(json.dumps(report, indent=2))
