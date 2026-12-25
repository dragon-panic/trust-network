"""Route each confined Application Host to its own local GTK process."""
import asyncio
import base64
from contextlib import asynccontextmanager
import json
from pathlib import Path

NAMES = ("Mira", "Jo", "Lee")
WINDOW = Path(__file__).resolve().parents[2] / "runtime/tn-app/src/desktop/console/window.py"
# Allow JSON escaping of a complete 256 KiB review plus the window metadata.
MAX_FRAME = 2 * 1024 * 1024
MAX_REPLY = 32 * 1024


def renderer(name):
    return ["/usr/bin/python3", "-I", "-B", "-c",
            'import runpy, sys; runpy.run_path(sys.argv[1])["main"](sys.argv[2])',
            str(WINDOW), name]


@asynccontextmanager
async def process(*args):
    child = await asyncio.create_subprocess_exec(
        *args, stdin=asyncio.subprocess.PIPE, stdout=asyncio.subprocess.PIPE)
    try:
        yield child
    finally:
        # The other end may be halfway through writing a large review when
        # the operator quits. Drain it while closing stdin to avoid a deadlock.
        try:
            await asyncio.wait_for(child.communicate(), 5)
        except TimeoutError:
            if child.returncode is None:
                child.kill()
            await child.communicate()


def write(pipe, value):
    pipe.write(json.dumps(value, separators=(",", ":")).encode() + b"\n")


async def display(lab, name, frames, clipboard):
    # Each direction has at most one outstanding frame. A close or restart
    # can still arrive while the host is busy or waiting for a decision.
    async with process(*renderer(name)) as window:
        incoming = asyncio.create_task(frames.get())
        command = asyncio.create_task(window.stdout.readline())
        try:
            while True:
                ready, _ = await asyncio.wait((incoming, command), return_when=asyncio.FIRST_COMPLETED)
                if command in ready:
                    line = command.result()
                    if not line:
                        if await window.wait():
                            raise RuntimeError(f"{name} GTK window failed. Check GTK 4, PyGObject and the display.")
                        return "close"
                    if len(line) > MAX_REPLY or not line.endswith(b"\n"):
                        raise ValueError("invalid GTK response")
                    message = json.loads(line)
                    if message in ({"lab": "quit"}, {"lab": "restart"}):
                        return message["lab"]
                    if message == {"lab": "paste"}:
                        write(window.stdin, {"lab_link": clipboard.get("link")})
                    else:
                        # Preserve tickets and UTF-8 across the smaller lab pipe records.
                        for start in range(0, len(line), 2048):
                            chunk = base64.b64encode(line[start:start + 2048]).decode()
                            write(lab.stdin, ["input", name, chunk])
                        await lab.stdin.drain()
                    command = asyncio.create_task(window.stdout.readline())
                if incoming in ready:
                    frame = incoming.result()
                    copied = json.loads(frame).get("copied")
                    if copied:
                        clipboard["link"] = copied
                    window.stdin.write(frame)
                    incoming = asyncio.create_task(frames.get())
        finally:
            incoming.cancel()
            command.cancel()
            await asyncio.gather(incoming, command, return_exceptions=True)


async def relay(lab):
    clipboard = {}
    pending = {name: bytearray() for name in NAMES}
    frames = {name: asyncio.Queue(maxsize=1) for name in NAMES}
    windows = {}
    restarting = set()

    def start(name):
        windows[name] = asyncio.create_task(display(lab, name, frames[name], clipboard))

    for name in NAMES:
        start(name)
    source = asyncio.create_task(lab.stdout.readline())
    try:
        while windows or restarting:
            ready, _ = await asyncio.wait([source, *windows.values()], return_when=asyncio.FIRST_COMPLETED)
            for name, task in list(windows.items()):
                if task in ready:
                    action = task.result()
                    if action == "quit":
                        return
                    del windows[name]
                    if action == "restart":
                        restarting.add(name)
                    write(lab.stdin, [action, name])
            if source not in ready:
                continue
            line = source.result()
            if not line:
                raise RuntimeError("network lab ended")
            event = json.loads(line)
            source = asyncio.create_task(lab.stdout.readline())
            name = event["name"]
            if event["event"] == "restarted":
                # Discard queued bytes and callbacks from the previous session.
                restarting.remove(name)
                pending[name].clear()
                frames[name] = asyncio.Queue(maxsize=1)
                start(name)
            elif event["event"] == "output" and name in windows:
                data = pending[name]
                data.extend(base64.b64decode(event["data"], validate=True))
                if len(data) > MAX_FRAME:
                    raise ValueError("oversized lab window frame")
                if data.endswith(b"\n"):
                    frames[name].put_nowait(bytes(data))
                    data.clear()
    finally:
        tasks = [source, *windows.values()]
        for task in tasks:
            task.cancel()
        await asyncio.gather(*tasks, return_exceptions=True)


async def launch(launcher):
    async with process(launcher, "desktops-gtk", "veth") as lab:
        async for line in lab.stdout:
            event = json.loads(line)
            if event["event"] == "desktops" and event.get("renderer") == "gtk":
                await relay(lab)
                return
        raise RuntimeError("GTK desktops unavailable. Rebuild the programs and install the current netlab launcher.")


def run(launcher):
    print("Starting three GTK desktops on private veth links...", flush=True)
    asyncio.run(launch(launcher))
