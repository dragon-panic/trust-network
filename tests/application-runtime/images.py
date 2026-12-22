"""Exercise a trusted image selection through two independently signed UI components."""
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

FIXTURES = Path(__file__).resolve().parents[2] / "experiments/local-applications/fixtures"


def check(binary):
    with tempfile.TemporaryDirectory() as work:
        root = Path(work)
        app = root / "tn-app"
        for name in ("tn-app", "tn-worker", "admissions.json"):
            shutil.copy(binary.parent / name, root / name)
        packages = root / "packages"
        packages.mkdir()
        for name in ("sidebar", "shortcuts"):
            shutil.copy(FIXTURES / (name + ".tnapp"), packages)
        source = root / "photo"
        source.write_text(json.dumps(dict(width=128, height=96, pixels=list(range(128))*96,
                                          inline={"private location": [3, 5, 9]})))
        output = root / "rendition"

        def release(*args, ok=True):
            p = subprocess.run([app, "releases", *args], cwd=root, capture_output=True, timeout=10)
            assert (p.returncode == 0) == ok, (args, p.stderr)
            return p.stdout

        def edit(name, *events, folder=packages):
            p = subprocess.run([app, "--profile", root / "private", "--line", "--shortcut", name,
                                "--packages", folder, "--import", source, "--export", output],
                               text=True, input="\n".join(["enter", *events, "quit", ""]),
                               capture_output=True, cwd=root, timeout=15)
            assert not p.returncode and "Worker lost" not in p.stdout and "private location" not in p.stdout, (
                p.stderr, p.stdout[-1300:])
            return p.stdout

        choose = ["activate 1", "yes"]
        crop = ["change 10 12 14 60 70", "activate 2", "yes"]
        for name, filename in [("Crop", "crop-previous"), ("Crop", "crop"), ("Square", "square")]:
            data = (FIXTURES / (filename + ".tnapp")).read_bytes()
            inbox = root / filename
            inbox.mkdir()
            shutil.copy(packages / "sidebar.tnapp", inbox)
            candidate = inbox / (name.lower()+".tnapp")
            digest = hashlib.sha256(data).hexdigest()
            release("receive", FIXTURES/(filename+".tnapp"), digest, candidate)
            info = json.loads(release("inspect", candidate))
            assert info["sha256"] == digest and info["declaration"]["app"] == name
            release("approve", candidate, "0"*64, "application", ok=False)
            release("approve", candidate, digest, "application")
            assert b"Select image" in release("preview", candidate)
            actions = [*choose, *(crop if name=="Crop" else ["activate 2", "yes"])]
            assert "Denied" in edit(name,"activate 1","no",folder=inbox)
            before = edit(name, *actions, folder=inbox)
            release("install", candidate)
            candidate.unlink()
            after = edit(name, *actions)
            for out in [before, after]:
                expected = "60 x 70" if name=="Crop" else "96 x 96"
                assert expected in out, out[-1900:]
            if name == "Square":
                assert "Left top width" not in after
                assert "Expired or invalid control" in edit(name,*choose,"change 10 1 2 3 4")
                break
            out = edit(name,*choose,"change 10 120 91 20 20","activate 2")
            if filename == "crop-previous":
                assert "Choose four coordinates" in out and "Save recipe" not in after
                continue
            assert "8 x 5" in out, out[-1600:]
            declined = edit(name,*actions,"activate 4","no")
            assert "Denied" in declined and not output.exists()
            saved = edit(name,*actions,"activate 3","yes","activate 4","yes")
            assert "Recipe saved" in saved and "Rendition exported" in saved, saved[-1900:]
            assert json.loads(output.read_bytes()) == dict(width=60,height=70,pixels=list(range(12,72))*70,inline={})
            reopened = edit(name,*choose)
            assert "12 14 60 70" in reopened
            assert "Failed" in edit(name,*actions,"activate 4","yes")
            source.write_text(source.read_text().replace("location", "locality"))
            assert "12 14 60 70" not in edit(name,*choose)
        print("Two releases, replacement, clipping, recipe revision, separate export and metadata exclusion passed")


if __name__ == "__main__":
    check(Path(sys.argv[1]).resolve() / "tn-app")
