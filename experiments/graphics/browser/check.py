"""Run the multimedia guest in a private headless Firefox profile."""
import base64
import json
from hashlib import sha256
from pathlib import Path
import subprocess
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent
GFX = HERE.parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "tests/fixtures"))
from participants import require_offline


def firefox(work, page):
    html = work / "trial.html"
    html.write_text(page)
    (work / "user.js").write_text(
        'user_pref("browser.dom.window.dump.enabled", true);\n'
        'user_pref("browser.aboutwelcome.enabled", false);\n'
        'user_pref("datareporting.policy.dataSubmissionEnabled", false);\n'
        'user_pref("browser.startup.firstrunSkipsHomepage", true);\n'
        'user_pref("media.autoplay.default", 0);\n'
        'user_pref("browser.shell.checkDefaultBrowser", false);\n'
        'user_pref("browser.startup.homepage_override.mstone", "ignore");\n'
    )
    env = dict(HOME=str(work), PATH="/usr/bin", LANG="C.UTF-8", XDG_RUNTIME_DIR=str(work))
    with (work / "out").open("w") as out, subprocess.Popen(
        ["/usr/bin/firefox", "--headless", "--no-remote", "--profile", work, html.as_uri()],
        env=env, stdout=out, stderr=subprocess.STDOUT,
    ) as proc:
        try:
            for _ in range(200):
                for line in (work / "out").read_text(errors="replace").split("\n")[:-1]:
                    if line.startswith("TN-RESULT "):
                        result = json.loads(line.removeprefix("TN-RESULT "))
                        if "error" in result:
                            raise RuntimeError(result)
                        return result
                if proc.poll() is not None:
                    break
                time.sleep(.1)
            raise RuntimeError((work / "out").read_text(errors="replace")[-2200:])
        finally:
            proc.terminate()
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                proc.kill()


def page(expected, preview=False, probe=False):
    data = {"map": (GFX / "river/valley.bin").read_bytes()}
    for name in ("river", "club"):
        data[name] = (GFX / "fixtures" / f"{name}.pkg").read_bytes()
        data[name + ".view"] = (GFX / "fixtures/views" / f"{name}.json").read_bytes()
        if sha256(data[name]).hexdigest() != expected[name]["package_sha256"]:
            raise ValueError(f"unreviewed {name} package")
    for name in ("photo.png", "music.opus", "interview.opus", "film.webm", "cue.opus"):
        data[name] = (GFX / "assets" / name).read_bytes()
    fixtures = json.dumps({key: base64.b64encode(b).decode() for key, b in data.items()})
    scripts = ["admit", "display", "player", "preview" if preview else "check"]
    if probe:
        scripts.append("preview-test")
    js = "\n".join((HERE / f"{src}.js").read_text() for src in scripts)
    css = (HERE / "preview.css").read_text() if preview else ""
    return f"""<!doctype html><html lang="en"><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'unsafe-inline' 'wasm-unsafe-eval'; img-src blob:; media-src blob:; style-src 'unsafe-inline'">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Millford · Valley and Friday programme</title><style>{css}</style><body>
<script>const fixtures = {fixtures};</script><script>{js}</script></body></html>"""


if __name__ == "__main__":
    expected = json.loads((HERE / "linux.json").read_text())
    if sys.argv[1:] == ["--preview"]:
        path = ROOT / "target/graphics/millford.html"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(page(expected, preview=True))
        print(path)
        sys.exit()
    require_offline()
    with tempfile.TemporaryDirectory() as tmp:
        if firefox(Path(tmp), page(expected, preview=True, probe=True)) != {"preview":"passed"}:
            raise RuntimeError("interactive preview failed")
    with tempfile.TemporaryDirectory() as tmp:
        result = firefox(Path(tmp), page(expected))
    for name, fields in expected.items():
        for key, value in fields.items():
            if result[name][key] != value:
                raise ValueError(f"{name} {key} mismatch: {result[name][key]}")
    print(json.dumps(result))
