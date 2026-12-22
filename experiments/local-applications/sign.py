"""Deterministic developer fixture only. Anyone can sign with this public test seed."""
import hashlib
import json
from pathlib import Path
import struct
import subprocess
import tempfile

FIXTURES = Path(__file__).resolve().parents[2] / "applications/guest-kit/fixtures"
# RFC 8032 section 7.1, test 1
SEED = bytes.fromhex("9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60")


def package(component, name, seed=SEED, **overrides):
    with tempfile.TemporaryDirectory() as tmp:
        key = Path(tmp) / "key.der"
        key.write_bytes(bytes.fromhex("302e020100300506032b657004220420") + seed)
        public = subprocess.check_output(["openssl", "pkey", "-inform", "DER", "-in", key,
                                          "-pubout", "-outform", "DER"])[-32:]
        fields = dict(app=name, publisher=list(public), length=len(component),
                      sha256=list(hashlib.sha256(component).digest()))
        fields.update(overrides)
        manifest = json.dumps(fields, sort_keys=True, separators=(",", ":")).encode()
        message = Path(tmp) / "message"
        message.write_bytes(b"tn-local-fixture-v1\0" + manifest)
        signature = subprocess.check_output(["openssl", "pkeyutl", "-sign", "-rawin",
                                             "-keyform", "DER", "-inkey", key, "-in", message])
        return signature + struct.pack("<I", len(manifest)) + manifest + component
