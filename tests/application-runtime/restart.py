"""Check installed local desktop recovery with no running services."""
from pathlib import Path
import re
import select
import os
import subprocess
import sys
import tempfile
import time


def check(program, root):
    # Exercise the installed entry point without a mode, selector or network.
    home = {"HOME": str(root)}
    default = subprocess.run([program], env=home, input="quit\n", text=True, capture_output=True,
                             check=True, timeout=10).stdout
    assert all(label in default for label in ("TN Private", "Applications", "F10 Host"))
    assert "Sidebar" not in default
    assert "\x1b" not in default and "Simulation" not in default
    help_text = subprocess.check_output([program, "--help"], env=home, text=True, timeout=5)
    assert "--demo" in help_text and "tn-app releases list" in help_text
    for retired in ("--desktop", "--files", "--viewer", "--photo", "--package", "--component",
                    "--signed", "--services", "--scripted-trial", "--file", "--source"):
        assert retired not in re.findall(r"--[a-z-]+", help_text), retired
        refused = subprocess.run([program, retired], env=home, input="", text=True,
                                 capture_output=True, timeout=5)
        assert refused.returncode and "tn-app [" in refused.stderr, retired

    profile = root / "private"
    args = [program, "--line", "--profile", profile, "--shortcut", "Notes"]
    env = {"TN_HOME": str(root / "absent")}

    def run(events, *flags, ok=True):
        p = subprocess.run([*args, *flags], env=env, input=events + "quit\n", text=True,
                           capture_output=True, timeout=30)
        assert (p.returncode == 0) == ok, (p.stdout, p.stderr)
        return p.stdout

    secret = "Orchard gate code"
    with subprocess.Popen(args, env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as child:
        try:
            child.stdin.write(f"enter\nchange 7 {secret}\n".encode())
            child.stdin.flush()
            end = time.monotonic() + 40
            seen = b""
            while secret.encode() not in seen:
                assert select.select([child.stdout], [], [], max(0, end - time.monotonic()))[0], seen
                chunk = os.read(child.stdout.fileno(), 16384)
                assert chunk, seen
                seen += chunk
            run("enter\n", ok=False)
        finally:
            child.kill()
            child.wait()
    out = run("enter\nactivate 9\n")
    assert "Personal / Local" in out and "Text: " + secret in out, out
    assert "Host approval" not in out and "Service accepted" not in out
    assert not any(s in out for s in ("Simulation", "Jazz Club", "Nightingale", "Friday"))
    assert secret not in run("next\nenter\nnext\nenter\n")
    assert secret not in run("", "--home", "none")
    assert secret in run("enter\n", "--home", "shortcuts")
    assert secret not in run("enter\n", "--profile", root / "elsewhere")
    assert not (root / "absent").exists()
    for path in profile.rglob("*"):
        assert not path.stat().st_mode & 0o077
        if path.is_file():
            assert secret.encode() not in path.read_bytes()
    for flag in ("--library", "--lose-reply", "--test-provider", "--different"):
        run("", flag, ok=False)
    key = profile / "work/installation"
    key.rename(key.with_suffix(".missing"))
    run("enter\n", ok=False)
    assert not key.exists()
    print("Recovered an encrypted private draft after host death. No service or demo data.")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        check(Path(sys.argv[1]).resolve() / "tn-app", Path(tmp))
