"""Check the Notes release vector with OpenSSL, without the signer or either host."""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

FIXTURES = Path(__file__).resolve().parents[3] / "applications/fixtures"
DOMAIN = b"tn-application-v1\0"
PUBLIC = bytes.fromhex("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a")
OTHER = bytes.fromhex("3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c")


def signed(public, message, signature):
    with TemporaryDirectory() as tmp:
        key, data, sig = (Path(tmp) / name for name in ("public.der", "message", "signature"))
        # SubjectPublicKeyInfo for Ed25519 (1.3.101.112).
        key.write_bytes(bytes.fromhex("302a300506032b6570032100") + public)
        data.write_bytes(message)
        sig.write_bytes(signature)
        result = subprocess.run(["openssl", "pkeyutl", "-verify", "-rawin", "-pubin",
                                 "-keyform", "DER", "-inkey", key, "-in", data,
                                 "-sigfile", sig], capture_output=True)
        if result.returncode not in (0, 1) or (result.returncode == 1 and b"Verification Failure" not in result.stdout):
            raise RuntimeError(result.stderr.decode())
        return result.returncode == 0


def verify(bundle):
    signature = bundle[:64]
    length = int.from_bytes(bundle[64:68], "little")
    if not 0 < length <= 4096:
        raise ValueError("invalid declaration size")
    raw, wasm = bundle[68:68 + length], bundle[68 + length:]
    if not signed(PUBLIC, DOMAIN + raw, signature):
        raise ValueError("invalid signature")
    manifest = json.loads(raw)
    if (bytes(manifest["publisher"]) != PUBLIC or manifest["app"] != "Notes"
            or manifest["sequence"] != 3 or manifest["interface"] != "tn:host@1.0.0"
            or len(wasm) != manifest["length"] or not 8 <= len(wasm) <= 1 << 20
            or sha256(wasm).digest() != bytes(manifest["sha256"])):
        raise ValueError("wrong release fields or component")
    return raw, wasm


def main():
    package = (FIXTURES / "notes.tnapp").read_bytes()
    raw, component = verify(package)
    alternate = (FIXTURES / "notes-readonly.tnapp").read_bytes()
    other, shared = verify(alternate)
    if (raw + b"\n" != (FIXTURES / "notes.json").read_bytes()
            or shared != component or component != (FIXTURES / "notes.wasm").read_bytes()
            or json.loads(raw).get("list_on_open") != 11 or "list_on_open" in json.loads(other)
            or json.loads(raw)["permissions"] == json.loads(other)["permissions"]):
        raise ValueError("unexpected fixture contents")
    signature = package[:64]
    for key, domain, declaration in (
        (PUBLIC, DOMAIN, raw.replace(b'"sequence":3', b'"sequence":4')),
        (PUBLIC, DOMAIN, raw.replace(b"read-text", b"list-items")),
        (PUBLIC, DOMAIN, other),
        (PUBLIC, DOMAIN, raw + b" "),
        (PUBLIC, DOMAIN[:-1], raw),
        (OTHER, DOMAIN, raw),
    ):
        if signed(key, domain + declaration, signature):
            raise ValueError("accepted a different statement")
    for altered in (package[:-1], package + b"x", package[:-1] + bytes([package[-1] ^ 1])):
        try:
            verify(altered)
        except ValueError:
            continue
        raise ValueError("accepted altered component")
    for label, data in [("declaration", raw), ("signed message", DOMAIN + raw),
                        ("component", component), ("bundle", package), ("read only", alternate)]:
        print(label, len(data), sha256(data).hexdigest())


if __name__ == "__main__":
    main()
