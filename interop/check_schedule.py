"""Cross-check only the fixed, public kit fixture with OpenSSL 3 HKDF."""
from hashlib import sha256
import hmac
import json
from pathlib import Path
import subprocess

from kit_vectors import pair
from wire import compact, identity


def main():
    fixture = json.loads(Path(__file__).with_name("kit.json").read_bytes())
    body = fixture["card"]["body"]
    pin = body["providers"][0]
    service = pin["route"]["body"]["service"]
    agreement = pin["agreement"]
    # The input is a public constant, never taken from a card or terminal.
    entropy = bytes(range(24))
    salt = bytes(range(32))
    assert bytes(body["salt"]) == salt

    def derive(label, *context):
        info = compact(["tn/kit/1", label, *context])
        return subprocess.check_output([
            "openssl", "kdf", "-binary", "-keylen", "32", "-digest", "SHA256",
            "-kdfopt", "hexkey:" + entropy.hex(), "-kdfopt", "hexsalt:" + salt.hex(),
            "-kdfopt", "hexinfo:" + info.hex(), "HKDF"])

    card = derive("card")
    recipient = derive("recipient")
    guid = derive("identity", service, agreement)
    proof = derive("possession", service, agreement)
    assert len({card, recipient, guid, proof}) == 4
    assert hmac.digest(card, compact(body), sha256) == bytes(fixture["card"]["tag"])
    assert pair(recipient)[0] == bytes(fixture["public"])
    assert identity(dict(id=list(guid[:16]), seed=list(proof))) == fixture["credential"]
    for label, original in (("identity", guid), ("possession", proof)):
        assert original != derive(label, body["signer"], agreement)
        assert original != derive(label, service, [0]*16)
    print("Verified all four public HKDF examples and both scope changes.")


if __name__ == "__main__":
    main()
