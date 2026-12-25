"""Follow one IDS link through a grant, rotation, edit and withdrawal."""
from pathlib import Path
import subprocess
import sys
import tempfile
import time
from urllib.parse import parse_qs, urlsplit

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tests/fixtures"))
from participants import install, note, require_offline


def trial(root, bins):
    home = install(root, bins, "home")
    tn = home.tn
    jo = ["--context", "jo@home"]

    def refused(link, reason):
        result = subprocess.run(["tn", *jo, "get", link], cwd=home.root, env=home.env,
                                capture_output=True, text=True, timeout=30)
        assert result.returncode and not result.stdout and reason in result.stderr, result
        print(f"  refused: {reason}")

    with home.operator(32), home.agent(72):
        item = note(home, "personal", "home", "Meet at the orchard")
        link = tn("address", item)
        pin = tn("address", item, "--pin")
        print("Stable link:", link)
        print("Exact link: ", pin)
        tn("persona", "create", "jo")
        subject = tn("network", "enroll", "jo", "--network", "home")["subject"]
        tn("access", "lookup", "notes", subject, "--allow")
        print("1. Jo can locate the collection.")
        refused(link, "resource permission denied")

        grant = tn("access", "grant", item, subject, "--through", str(int(time.time()) + 3600))
        original = tn(*jo, "describe", "item", pin)["evidence"]
        receipt = original["receipt"]["body"]
        digest = bytes(receipt["record"]).hex()
        assert parse_qs(urlsplit(pin).query)["digest"] == [digest]
        assert tn(*jo, "get", link)["value"] == "Meet at the orchard"
        print("2. Jo reads revision 1. Compare the pin with the IDS receipt.")
        print("  signed record:    ", digest)
        print("  signed resolution:", bytes(receipt["resolution"]).hex())

        tn("key", "rotate", "--to", "winter")
        assert tn(*jo, "describe", "item", pin)["evidence"] == original
        print("3. Mira rotates her key. The original evidence still verifies.")

        (home.root / "entry").write_text("Meet at the north gate")
        tn("put", item, "entry", "--schema", "personal/note/1", "--expected", "1")
        changed = tn(*jo, "describe", "item", link)["evidence"]
        assert changed["record"]["body"]["revision"] == 2
        assert changed["record"]["issuer"]["id"] == original["record"]["issuer"]["id"]
        assert changed["record"]["issuer"]["key"] != original["record"]["issuer"]["key"]
        print("4. Same subject, new signing key. Stable link:", tn(*jo, "get", link)["value"])
        refused(pin, "current record does not match the pinned revision")

        tn("access", "withdraw", grant["grant"])
        print("5. Mira withdraws the item grant.")
        refused(link, "resource permission denied")
        assert tn("get", link)["value"] == "Meet at the north gate"
        print("  Mira still reads revision 2.")


if __name__ == "__main__":
    require_offline()
    with tempfile.TemporaryDirectory() as directory:
        trial(Path(directory), Path("target/debug").resolve())
