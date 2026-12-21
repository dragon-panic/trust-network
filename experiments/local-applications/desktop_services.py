"""Local services and restricted packages. Run only with the installed IPC launcher."""
from hashlib import sha256
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
BIN = ROOT / "target/debug"
sys.path.insert(0, str(HERE.parent / "network"))
from local import Installation, require_offline
from files_trial import serve


def build():
    subprocess.run(["cargo", "build", "--locked", "--offline", "-p", "tn-app",
                    "--features", "files,desktop"], check=True)
    subprocess.run(["cargo", "build", "--locked", "--offline", "--release",
                    "--manifest-path", HERE / "Cargo.toml", "--target-dir", BIN.parent,
                    "-p", "tn-worker", "--features", "restricted"], check=True)
    shutil.copy(BIN.parent / "release/tn-worker", BIN / "tn-worker")


def trial(root):
    app = Installation(root, BIN)
    app.tn("init", "--network", "home", "--console-stdin", data=app.password * 2)
    with serve(app, ["tn", "start"], b"yes\n" * 80, ["stop"]), \
         serve(app, ["tn-agent", "serve", "--files"], app.password + b"yes\n"*300, ["agent", "lock"]):
        people = {}
        for name in ("nightingale", "dragon", "jo"):
            app.tn("persona", "create", name)
            people[name] = app.tn("network", "enroll", name, "--network", "home")["subject"]
        app.tn("persona", "use", "nightingale", "--network", "home")
        info = app.tn("whoami")
        assert info["identity"] == people["nightingale"]
        app.tn("collection", "create", "notes", "--schema", "personal/note/1")
        app.tn("collection", "create", "tn-publications", "--schema", "tn/publication/1")
        app.tn("collection", "create", "recordings", "--schema", "personal/recording/1")
        app.tn("collection", "create", "pictures", "--schema", "personal/photo/1")
        dragon = ["--context", "dragon@home"]
        jo = ["--context", "jo@home"]
        app.tn(*dragon, "collection", "create", "pictures", "--schema", "personal/photo/1")
        for ctx in ([], dragon):
            app.tn(*ctx, "collections")

        def source(ctx, collection, name, schema, generator):
            path = root / name
            subprocess.run(["ffmpeg", "-loglevel", "error", "-f", "lavfi", "-i", generator,
                            "-t", "0.25", "-threads", "1", path], check=True)
            address = collection + "/" + sha256(name.encode()).hexdigest()
            app.tn(*ctx, "put", address, path, "--schema", schema, "--expected", "0")
            return app.tn(*ctx, "address", address, "--pin")

        config = dict(network=info["network"], nightingale=people["nightingale"], dragon=people["dragon"],
                      recording=source([], "recordings", "trio.ogg", "personal/recording/1",
                                       "sine=frequency=440:duration=0.25"),
                      hall=source([], "pictures", "hall.jpg", "personal/photo/1", "color=c=blue:s=64x64:r=1"),
                      private_photo=source(dragon, "pictures", "private.jpg", "personal/photo/1",
                                           "color=c=green:s=64x64:r=1"))
        print("Local network, three identities and three exact media revisions ready", flush=True)
        home = app.tn("publication", "home")
        text = "Friday at six"
        invitation = root / "trial.json"
        for expected, (nav, editor) in enumerate((h, e) for h in ("sidebar", "shortcuts")
                                                for e in ("Notes", "Quill")):
            key = sha256(f"friday-{expected}".encode()).hexdigest()
            invitation.write_text(json.dumps(dict(config, note_key=key, expected=expected,
                                                 drop_edition_reply=expected == 3)))
            select, field, save, finish = ([], 7, 9, 10) if editor == "Notes" else (["next"] * 3, 41, 42, 43)
            events = ["next", "enter", "next", "enter", "activate 1", *select, "enter",
                      f"change {field} {text}", f"activate {save}", "yes", f"activate {finish}", "yes",
                      "activate 5", "yes", "activate 2", "enter", "activate 3", "enter", "no",
                      "activate 3", "next", "enter", "activate 6", "no", "activate 6", "yes", "quit"]
            proc = subprocess.run(["tn-app", "--desktop", "--packages", HERE / "fixtures", "--home", nav,
                                   "--services", invitation, "--scripted-trial", "--line"], cwd=root,
                                  env=app.env, input="\n".join(events)+"\n", text=True,
                                  capture_output=True, timeout=80)
            marker = "Signed edition reconciled" if expected == 3 else "Signed edition accepted"
            assert proc.returncode == 0 and marker in proc.stdout, (proc.stderr, proc.stdout[-5000:])
            assert "Disclose Dragon's private photo reference?" in proc.stdout
            assert proc.stdout.count("Host approval - sign one edition") == 2
            assert f"{editor} 1.0.0" in proc.stdout and text in proc.stdout.split("Reference returned")[-1]
            # The host and all its workers have exited. Read through an independent SDK client.
            opened = app.tn("publication", "open", home)
            assert opened["publisher"] == people["nightingale"]
            document = opened["document"]
            assert document["title"] == "Friday at the Village Hall"
            note = app.tn("address", "notes/" + key, "--pin")
            assert app.tn("get", note)["value"] == text
            refs = {r["name"]: r["address"] for r in document["entries"][0]["references"]}
            assert refs == dict(invitation=note, recording=config["recording"], photograph=config["hall"])
            if not expected:
                disclose = app.tn("publication", "disclose", home)
                app.tn("publication", "disclose", home, "--approve", disclose["approve"])
            release = app.tn("publication", "release", opened["exact"], "--expected", str(expected))
            assert release["sequence"] == expected + 1
            public = app.tn(*jo, "publication", "public", home)
            assert public["exact"] == opened["exact"] and public["document"] == document
            for target in (note, config["recording"]):
                denied = subprocess.run(["tn", *jo, "get", target], env=app.env, cwd=root,
                                        capture_output=True, timeout=15)
                assert denied.returncode != 0 and text.encode() not in denied.stdout
            print(nav, editor, marker, "verified independently, Jo sees edition", expected+1,
                  "without access to the note or recording", flush=True)


if __name__ == "__main__":
    require_offline()
    build()
    with tempfile.TemporaryDirectory() as folder:
        trial(Path(folder))
