"""Run one disposable participant inside a netlab machine, after its link probe."""
import base64
import json
import os
from pathlib import Path
import secrets
import select
import subprocess
import sys
import tempfile
import termios
import time

NAME = {"relay": "Mira", "laptop": "Jo", "host": "Lee"}[sys.argv[1]]
PERSON = NAME.lower()
HOME = Path("/tmp", PERSON)
PASSWORD = secrets.token_hex(24).encode() + b"\n"
SHORTCUTS = ["--shortcut", "Publisher", "--shortcut", "Reader", "--shortcut", "Notes"]
os.environ.update(TN_HOME=str(HOME), TERM="tmux-256color", PATH="/work:/usr/bin:/bin")
os.umask(0o077)


def send(message):
    print(json.dumps(message, separators=(",", ":")), flush=True)


# Keep select() and the terminal input stream in sync across rapid keys.
CONTROL = os.fdopen(0, "rb", buffering=0, closefd=False)


def receive():
    return json.loads(CONTROL.readline(32768))


def expect(value, message):
    if not value:
        raise RuntimeError(f"{NAME}: {message}")


def tn(*args, data=b""):
    result = subprocess.run(["tn", "-o", "json", *args], input=data,
                            capture_output=True, timeout=30)
    if result.returncode:
        raise RuntimeError(f"{NAME}: tn {args[:2]}: {result.stderr[-500:]!r}")
    return json.loads(result.stdout)


def console(program, *args, decisions):
    # The disposable signing agent gets a finite script. Desktop permission
    # questions go to the participant's terminal, never to this file.
    with tempfile.TemporaryFile() as answers:
        answers.write(decisions)
        answers.seek(0)
        child = subprocess.Popen([program, *args, "--console-stdin"], stdin=answers,
                                 stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
    expect(select.select([child.stdout], [], [], 20)[0], "console timeout")
    line = child.stdout.readline()
    expect(b"ready" in line, f"{program} failed to start")
    return child, line


def setup():
    central = NAME == "Mira"
    peers = ("Jo", "Lee") if central else (NAME,)
    links = {peer: subprocess.Popen(["desktop-link", "server" if central else "client", peer],
                                    stdin=subprocess.PIPE, stdout=subprocess.PIPE) for peer in peers}
    send({peer: json.loads(link.stdout.readline()) for peer, link in links.items()})
    contacts = receive()
    for peer, link in links.items():
        link.stdin.write(json.dumps(contacts[peer]).encode() + b"\n")
        link.stdin.flush()
        expect(link.stdout.readline() == b"ready\n", "link startup")

    if central:
        tn("init", "--network", "home", "--console-stdin", data=PASSWORD * 2)
        operator, line = console("tn", "start", "--records", decisions=b"yes\n" * 32)
        directory = json.loads(line)["directory"]
        invitation = tn("network", "invite", "home")
        send({"directory": directory, "link": invitation["link"],
              "fingerprint": invitation["fingerprint"]})
    else:
        invitation = receive()
        directory = invitation["directory"]
        join = ("network", "join", "--link", invitation["link"])
        expect(tn(*join, "--inspect")["fingerprint"] == invitation["fingerprint"], "wrong pin")
        tn(*join, "--name", "home", "--fingerprint", invitation["fingerprint"])
        subprocess.run(["tn-agent", "init", "--console-stdin"], input=PASSWORD * 2,
                       stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, check=True, timeout=20)

    first, _ = console("tn-agent", "serve", decisions=PASSWORD + b"yes\n" * 64)
    tn("persona", "create", PERSON)
    subject = tn("network", "enroll", PERSON, "--network", "home")["subject"]
    tn("persona", "use", PERSON, "--network", "home")
    for name, schema in (("notes", "personal/note/1"), ("tn-publications", "tn/publication/1"),
                         ("tn-works", "tn/work/post/1")):
        tn("collection", "create", name, "--schema", schema)
    reading = tn("private", "create", "reading")["collection"]
    expect(not tn("collections")["incomplete"], "collection discovery")
    home = tn("publication", "home")
    tn("agent", "lock")
    expect(first.wait(timeout=10) == 0, "agent shutdown")
    agent, _ = console("tn-agent", "serve", "--desktop", "--publications", "--channels", "--reading-collection",
                       reading, "--idle-seconds", "86400", decisions=PASSWORD + b"yes\n" * 4096)
    tn("program", "--network", "home", "bind", "tn-app", PERSON)
    tn("program", "--network", "home", "use", "tn-app", PERSON)
    send(dict(subject=subject, home=home, reading=reading, directory=directory))
    request = receive()
    if central:
        members = [part for actor in request["authors"] if actor != subject
                   for part in ("--member", actor)]
        result = tn("channel", "create", "water", "--directory", directory, *members)
    else:
        authors = [part for actor in request["authors"] for part in ("--author", actor)]
        result = tn("channel", "follow", request["channel"], *authors)
    expect(set(result["authors"]) == set(request["authors"]), "channel source list")
    send(result["channel"])
    expect(receive() == "seal", "missing setup boundary")
    for link in links.values():
        link.stdin.write(b"seal\n")
        link.stdin.flush()
        expect(link.stdout.readline() == b"sealed\n", "link seal")
    # Check the signed packages and worker under the actual persona. Keep
    # the first interactive profile pristine, including drafts and history.
    with tempfile.TemporaryDirectory() as scratch:
        for shortcut, label in [("Publisher", "Personal feed"),
                                ("Reader", "Read public edition or work")]:
            frame = desktop(shortcut, profile=scratch)
            expect(label in frame, f"{shortcut} did not open. Rebuild with tests/netlab/desktops. "
                   + frame[-220:])
    send("sealed")
    return home, [*links.values(), agent, *([operator] if central else [])]


def desktop(shortcut, *events, profile=None, review=(), prompts=0, copy=False):
    if review:
        # Review the whole session, then the app-specific evidence. Home
        # only receives the two navigation requests, never the activity.
        index = 3 if shortcut == "Publisher" else 4
        events = (*events, "nav", *(["next"] * 4), "enter", "back",
                  "nav", "previous", "enter", "next", "next", "enter",
                  *(["next"] * index), "enter")
    cmd = ["tn-app", "--network", "home", "--shortcut", shortcut, "--line"]
    if profile:
        cmd.extend(["--profile", profile])
    result = subprocess.run(cmd, text=True, input="\n".join(["enter", *events, "quit", ""]),
                            capture_output=True, timeout=40)
    expect(result.returncode == 0, result.stderr[-500:])
    question = "Make your publications discoverable?"
    expect(result.stdout.count(question) == prompts, result.stdout[-2800:])
    if "activate 25" in events or "activate 20" in events:
        # Only the first setup and optional location disclosure ask a
        # desktop question. A normal post needs no other answer.
        setup = int("activate 25" in events)
        expect(result.stdout.count("Set up Personal feed for public posts?") == setup, result.stdout[-2800:])
        expect(result.stdout.count("Host approval") == setup + prompts, result.stdout[-2800:])
    if profile:
        first = result.stdout.split("Frame ", 2)[1]
        sidebar = [row.partition("|")[0].strip() for row in first.splitlines() if "|" in row]
        expect(sidebar[7:10] == ["Review", "Permissions", "Observer"], sidebar)
        expect(sidebar[:4] == ["Networks  Ctrl-N", "Personal", "* Home", "In Home"], sidebar)
    if review:
        expect("All observed work" in result.stdout and "attempts" in result.stdout,
               result.stdout[-1800:])
        expect("Permissions / By application" in result.stdout, result.stdout[-1800:])
        title = "Activity - " + ("Publisher" if shortcut == "Publisher" else "Reader and Gazette")
        _, _, activity = result.stdout.partition(title)
        for marker in review:
            expect(marker in activity, f"Missing {marker}: {activity[:1300]}")
    if copy:
        # Only the host prints this record outside the rendered columns.
        copied, = [line.removeprefix("Copied ") for line in result.stdout.splitlines()
                   if line.startswith("Copied ")]
        return copied
    return "".join(line.partition("|")[2].strip() for line in result.stdout.splitlines())


def check(home, source):
    if source is None:
        if NAME == "Mira":
            output = desktop("Notes", "change 7 Orchard gate", "activate 9", "notes-both",
                             "activate 12", "change 7 Saturday", "activate 9")
            expect("Save changes" in output, output[-1500:])
            output = desktop("Notes", "activate 101", "change 7 New time", "activate 9")
            expect("Text: Orchard gate" in output and "Saturday" in output, output[-1500:])
            expect(sorted(r["revision"] for r in tn("ls", "notes")["records"]) == [1, 2],
                   "Notes did not retain both items and revise just one")
        setup = ("activate 25", "yes", "yes")
        if NAME == "Mira":
            stopped = desktop("Publisher", "activate 25", "yes", "no", prompts=1)
            expect("Post publicly to Personal feed" not in stopped, "declined feed opened")
            expect(not tn("ls", "tn-works")["records"], "declining discovery saved a post")
            expect(not tn("ls", "tn-publications")["records"], "declining discovery changed the feed")
            output = desktop("Publisher", *setup, "change 116 The roses are blooming.", "activate 20",
                             prompts=1, review=["IDS saved revision 1", "Server location shared",
                                                "Verified public revision 1 at sequence 1"])
        else:
            stopped = desktop("Publisher", "activate 25", "no")
            expect("Post publicly to Personal feed" not in stopped, "cancelled setup opened the feed")
            draft = desktop("Publisher", *setup, "change 116 A letter from " + NAME, prompts=1)
            expect("Post publicly to Personal feed" in draft, draft[-1200:])
            expect(not tn("ls", "tn-works")["records"], "setup sent a draft")
            expect(not tn("ls", "tn-publications")["records"], "setup published a feed")
            # The destination and draft both survive a restart.
            output = desktop("Publisher", "activate 20")
        expect("Posted to your feed." in output, output[-1800:])
        post, = tn("ls", "tn-works")["records"]
        expect(post["revision"] == 1, "unexpected second edit")
        if NAME == "Mira":
            first, = tn("publication", "public", home)["document"]["entries"]
            output = desktop("Publisher", "change 116 Come see the roses.", "activate 20")
            expect("Posted to your feed." in output, output[-1800:])
            newer, older = tn("publication", "public", home)["document"]["entries"]
            expect(older == first and newer["id"] != older["id"], "first post lost or replaced")
            works = tn("ls", "tn-works")["records"]
            expect(len(works) == 2 and post in works, "duplicate or missing post")
        link = desktop("Publisher", "activate 21", "yes", "copy 24", copy=True)
        expect(link == home, "Publisher did not copy the stable feed link")
        send(link)
        return
    else:
        author, address = source
        output = desktop("Reader", "change 100 " + address, "activate 2", "yes",
                         "activate 1001", "yes", "yes", review=["Reader received a page of text"])
        label, message = (("Open post 2", "Come see the roses.") if author == "Mira"
                          else ("Open post 1", "A letter from " + author))
        expect(label in output and message in output, output[-1800:])
    send("ok")


def check_channel(action):
    steps = {"post": 0, "reply": 6, "catch-up": 3, "resume": 6}
    events = ["activate 102", "yes", "activate 2", *(["next"] * steps[action]),
              "enter", "activate 2", "yes"]
    if action == "post":
        events += ["change 1 Water crossed the road", "activate 12", "yes"]
    elif action == "reply":
        events += ["change 1 Turn uphill", "activate 15", "yes"]
    started = time.monotonic()
    output = desktop("Resources", *events)
    elapsed = round((time.monotonic() - started) * 1000)
    expect("0 source gaps" in output, output[-2200:])
    if action in ("post", "reply"):
        expect("Sent." in output, output[-2200:])
    if action != "post":
        expect("Water crossed the road" in output, output[-2200:])
    if action in ("catch-up", "resume"):
        expect("Turn uphill" in output and "reply to" in output, output[-2200:])
    send(dict(action=action, participant=NAME, elapsed_ms=elapsed))


def window_host():
    return subprocess.Popen(["tn-app", "--network", "home", "--view-stream", *SHORTCUTS],
                            stdin=subprocess.PIPE, stdout=subprocess.PIPE)


def window(children):
    # No terminal, display sockets or keyboard shortcuts on this path. Each
    # host owns fresh pipes. Never complete a partial reply after a restart.
    while True:
        with window_host() as app:
            pending = bytearray()
            while True:
                expect(all(p.poll() is None for p in children), "operator, agent or link stopped")
                ready = select.select([app.stdout, 0], [], [], 1)[0]
                if app.stdout in ready:
                    data = os.read(app.stdout.fileno(), 4096)
                    expect(data, "window host stopped")
                    send(base64.b64encode(data).decode())
                if 0 not in ready:
                    continue
                action, *args = receive()
                if action in ("restart", "close"):
                    # EOF cancels a pending review. Drain the last frame so
                    # a host blocked writing it can finish and close cleanly.
                    app.communicate(timeout=30)
                    expect(app.returncode == 0, "window shutdown failed")
                    break
                expect(action == "input", "unsupported window action")
                pending.extend(base64.b64decode(args[0], validate=True))
                expect(len(pending) <= 32768, "oversized window reply")
                if pending.endswith(b"\n"):
                    app.stdin.write(pending)
                    app.stdin.flush()
                    pending.clear()
        if action == "close":
            send(["closed"])
            return
        send(["restarted"])


def check_window(home, address):
    # Exercise the trusted display protocol without giving the supervisor
    # the contents of a private frame, a review ticket or a GTK dependency.
    def run(shortcut, *steps):
        with window_host() as app:
            view = json.loads(app.stdout.readline())
            for step in (shortcut, *steps):
                if isinstance(step, dict):
                    reply = step
                elif step in ("allow", "notes-both"):
                    expect(view["kind"] == "review" and not view["controls"], "missing host review")
                    reply = dict(action=step)
                else:
                    ids = [n for c in view["controls"] if "Button" in c
                           for n, label in [c["Button"]] if label in (step, "Go to " + step)]
                    expect(len(ids) == 1, f"missing or ambiguous button {step} in {view['title']}")
                    reply = dict(action="activate", id=ids[0])
                app.stdin.write(json.dumps(dict(ticket=view["ticket"], **reply)).encode() + b"\n")
                app.stdin.flush()
                view = json.loads(app.stdout.readline())
            app.communicate(timeout=10)
            expect(app.returncode == 0, "window check failed")
            return view

    post = "The roses are blooming."
    if NAME == "Mira":
        view = run("Publisher", "Personal feed", "allow", "allow",
                   dict(action="change", id=116, value=post), "Post publicly to Personal feed",
                   "Show my feed link", "allow", dict(action="copy", id=24))
        expect(view["copied"] == home, "Publisher returned the wrong address")
        send(view["copied"])
    elif NAME == "Jo":
        view = run("Reader", dict(action="change", id=100, value=address),
                   "Read public edition or work", "allow", "Open post 1", "allow", "allow")
        expect(post in json.dumps(view["controls"]), "Reader missed Mira's post")
        send("read")
    else:
        note = "Orchard gate"
        run("Notes", dict(action="change", id=7, value=note), "Save note", "notes-both")
        view = run("Notes", dict(action="activate", id=100))
        expect(any(c.get("Multiline", {}).get("value") == note for c in view["controls"]),
               "Notes did not restore the saved text")
        send("reopened")


def terminal(home, children):
    size = (30, 110)
    master, slave = os.openpty()
    termios.tcsetwinsize(slave, size)
    command = ["tn-app", "--network", "home", "--tui", *SHORTCUTS]
    while True:
        app = subprocess.Popen(command, stdin=slave, stdout=slave, stderr=slave)
        while app.poll() is None:
            expect(all(p.poll() is None for p in children), "operator, agent or link stopped")
            ready = select.select([master, 0], [], [], 1)[0]
            if master in ready:
                send(base64.b64encode(os.read(master, 4096)).decode())
            if 0 in ready:
                action, *args = receive()
                if action == "resize":
                    rows, cols = args
                    termios.tcsetwinsize(slave, (rows, cols))
                elif action == "input":
                    data = base64.b64decode(args[0], validate=True)
                    if b"\x07" in data:
                        try:
                            address = tn("publication", "open", home)["exact"].encode()
                            exact = b"\033[200~" + address + b"\033[201~"
                        except RuntimeError:
                            exact = b""
                        data = data.replace(b"\x07", exact, 1).replace(b"\x07", b"")
                    if data:
                        expect(os.write(master, data) == len(data), "partial keyboard write")
                else:
                    raise ValueError("unsupported terminal action")
        expect(app.returncode == 0, "desktop stopped")


def main():
    home, children = setup()
    while True:
        request = receive()
        if request == "terminal":
            terminal(home, children)
        elif request == "window":
            window(children)
        elif isinstance(request, dict) and "check-window" in request:
            check_window(home, request["check-window"])
        elif isinstance(request, dict) and "private" in request:
            check_channel(request["private"])
        elif request == "publish":
            check(home, None)
        else:
            check(home, request)


main()
