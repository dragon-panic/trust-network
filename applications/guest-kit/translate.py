"""Build an offline language pack from an exported inventory and translated data."""
import argparse
import json
from pathlib import Path
import subprocess
import tempfile


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("inventory", type=Path)
    cli.add_argument("translations", type=Path)
    cli.add_argument("language")
    cli.add_argument("revision", type=int)
    cli.add_argument("key", type=Path, help="translator's Ed25519 PEM")
    cli.add_argument("output", type=Path)
    cli.add_argument("--host", default="tn-app")
    args = cli.parse_args()
    inventory = json.loads(args.inventory.read_bytes())
    digest = subprocess.check_output([args.host, "catalog", "check", args.inventory,
                                      args.translations], text=True).strip()
    if inventory["digest"] != digest:
        cli.error("inventory changed")
    public = subprocess.check_output(["openssl", "pkey", "-in", args.key, "-pubout",
                                      "-outform", "DER"])
    if len(public) != 44 or not public.startswith(bytes.fromhex("302a300506032b6570032100")):
        cli.error("expected Ed25519")
    translator = public[-32:].hex()
    body = json.dumps(dict(app=inventory["app"], publisher=inventory["publisher"], inventory=digest,
                           translator=translator, language=args.language, revision=args.revision,
                           entries=json.loads(args.translations.read_bytes())),
                      ensure_ascii=False, separators=(",", ":")).encode()
    with tempfile.TemporaryDirectory() as folder:
        message = Path(folder) / "message"
        message.write_bytes(b"tn-language-pack-v1\0" + body)
        signature = subprocess.check_output(["openssl", "pkeyutl", "-sign", "-rawin",
                                             "-inkey", args.key, "-in", message])
    with args.output.open("xb") as output:
        output.write(signature + body)
    print(translator)


if __name__ == "__main__":
    main()
