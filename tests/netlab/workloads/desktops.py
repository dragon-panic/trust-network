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

NAME = {"relay": "Mira", "laptop": "Jo", "host": "Lee"}[sys.argv[1]]
PERSON = NAME.lower()
HOME = Path("/tmp", PERSON)
PASSWORD = secrets.token_hex(24).encode() + b"\n"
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
    agent, _ = console("tn-agent", "serve", "--desktop", "--publications", "--reading-collection",
                       reading, "--idle-seconds", "86400", decisions=PASSWORD + b"yes\n" * 4096)
    tn("app", "bind", "tn-app", PERSON)
    tn("app", "use", "tn-app", PERSON)
    send(dict(subject=subject, home=home, reading=reading, directory=directory))
    expect(receive() == "seal", "missing setup boundary")
    for link in links.values():
        link.stdin.write(b"seal\n")
        link.stdin.flush()
        expect(link.stdout.readline() == b"sealed\n", "link seal")
    # Check the signed packages and worker under the actual persona. Keep
    # the first interactive profile pristine, including drafts and history.
    with tempfile.TemporaryDirectory() as scratch:
        for shortcut, label in [("Publisher", "Post to my feed"),
                                ("Reader", "Read public edition or work")]:
            frame = desktop(shortcut, profile=scratch)
            expect(label in frame, f"{shortcut} did not open. Rebuild with tests/netlab/desktops. "
                   + frame[-220:])
    send("sealed")
    return home, [*links.values(), agent, *([operator] if central else [])]


def desktop(shortcut, *events, profile=None, review=(), prompts=0):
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
    return "".join(line.partition("|")[2].strip() for line in result.stdout.splitlines())


def check(home, source):
    if source is None:
        if NAME == "Mira":
            desktop("Publisher", "change 116 The roses are blooming.", "activate 20", "yes", "no",
                    prompts=1)
            expect(not tn("ls", "tn-works")["records"], "declining discovery saved a post")
            # The original text survives cancelling and reopening the app.
            output = desktop("Publisher", "activate 20", "yes", "yes", "yes", "yes",
                             prompts=1, review=["IDS saved revision 1", "Server location shared",
                                                "Verified public revision 1 at sequence 1"])
        else:
            # Stop at each public decision. Reopening and retrying must use
            # the exact post already saved, even if it is public by link.
            publish = NAME == "Lee"
            replies = ("yes", "no") if publish else ("no",)
            stopped = desktop("Publisher", "change 116 A letter from " + NAME,
                              "activate 20", "yes", "yes", *replies, prompts=1)
            cue = "Post public by link" if publish else "Post saved privately"
            expect(cue in stopped, stopped[-1200:])
            expect(not tn("ls", "tn-publications")["records"], "feed changed on denial")
            remaining = ("yes",) if publish else ("yes", "yes")
            output = desktop("Publisher", "activate 20", *remaining)
        expect("Posted to your feed." in output, output[-1800:])
        post, = tn("ls", "tn-works")["records"]
        expect(post["revision"] == 1, "unexpected second edit")
        if NAME == "Mira":
            first, = tn("publication", "public", home)["document"]["entries"]
            output = desktop("Publisher", "change 116 Come see the roses.", "activate 20",
                             "yes", "yes", "yes")
            expect("Posted to your feed." in output, output[-1800:])
            newer, older = tn("publication", "public", home)["document"]["entries"]
            expect(older == first and newer["id"] != older["id"], "first post lost or replaced")
        output = desktop("Publisher", "activate 21", "yes")
        expect(home in output, "Publisher did not show the stable feed link")
    else:
        author, address = source
        output = desktop("Reader", "change 100 " + address, "activate 2", "yes",
                         "activate 1001", "yes", "yes", review=["Reader received a page of text"])
        label, message = (("Open post 2", "Come see the roses.") if author == "Mira"
                          else ("Open post 1", "A letter from " + author))
        expect(label in output and message in output, output[-1800:])
    send("ok")


def terminal(home, children):
    size = (30, 110)
    master, slave = os.openpty()
    termios.tcsetwinsize(slave, size)
    command = ["tn-app", "--network", "home", "--tui", "--shortcut", "Publisher",
               "--shortcut", "Reader", "--shortcut", "Notes"]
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
        elif request == "publish":
            check(home, None)
        else:
            check(home, request)


main()
