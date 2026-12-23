"""Deterministic developer fixture only. Anyone can sign with this public test seed."""
import hashlib
import json
from pathlib import Path
import struct
import subprocess
import tempfile
import uuid

FIXTURES = Path(__file__).resolve().parents[3] / "applications/fixtures"
# RFC 8032 section 7.1, test 1
SEED = bytes.fromhex("9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60")


def package(component, name, seed=SEED, **overrides):
    with tempfile.TemporaryDirectory() as tmp:
        key = Path(tmp) / "key.der"
        key.write_bytes(bytes.fromhex("302e020100300506032b657004220420") + seed)
        public = subprocess.check_output(["openssl", "pkey", "-inform", "DER", "-in", key,
                                          "-pubout", "-outform", "DER"])[-32:]
        # Synthetic enrollment only. Real publishers use the network and
        # subject assigned at enrollment, including after key rotation.
        network = uuid.uuid5(uuid.NAMESPACE_URL, "urn:tn:fixture-network")
        fields = dict(app=name, publisher=list(public), length=len(component),
                      network=list(network.bytes), subject=list(uuid.uuid5(network, name).bytes),
                      sequence=1, description="",
                      sha256=list(hashlib.sha256(component).digest()))
        fields.update(overrides)
        manifest = json.dumps(fields, sort_keys=True, separators=(",", ":")).encode()
        if len(manifest) > 4096:
            raise ValueError("declaration too large")
        message = Path(tmp) / "message"
        message.write_bytes(b"tn-application-v1\0" + manifest)
        signature = subprocess.check_output(["openssl", "pkeyutl", "-sign", "-rawin",
                                             "-keyform", "DER", "-inkey", key, "-in", message])
        return signature + struct.pack("<I", len(manifest)) + manifest + component
