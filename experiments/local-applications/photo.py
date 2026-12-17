"""Check the same signed editor in preview and after explicit local installation."""
from pathlib import Path
import hashlib
import json
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]


def trial(binary):
    with tempfile.TemporaryDirectory() as scratch:
        root = Path(scratch)

        def call(*args, data=b"", ok=True):
            result = subprocess.run([binary, "--photo", *args], input=data, capture_output=True,
                                    cwd=root, timeout=8)
            assert (result.returncode == 0) == ok, result
            return result.stdout

        call("sample", "dev")
        call("sample", "other")
        key = "dev/publisher.json"
        for version in ("1.3", "1.4"):
            file = f"dev/crop-{version}.tnp"
            info = json.loads(call("inspect", key, file))
            package = (root / file).read_bytes()
            assert len(package) > 32768 and info["package"] == list(hashlib.sha256(package).digest())
            component = (HERE / "fixtures" / f"crop-{version}.wasm").read_bytes()
            assert info["manifest"]["parts"][0]["payload"]["sha256"] == list(hashlib.sha256(component).digest())
            call("inspect", "other/publisher.json", file, ok=False)
            call("install", key, file, version, data=b"no\n", ok=False)
            assert not (root / version).exists()
            coords = b"12 14 60 70\n"
            preview = call("preview", key, file, data=b"yes\n" + coords)
            call("install", key, file, version, data=b"yes\n")
            assert (root / version / "package").read_bytes() == package
            (root / file).unlink()
            opened = call("open", key, version, data=coords)
            assert json.loads(opened.splitlines()[0]) == json.loads(preview.splitlines()[0]) == info
            result = lambda data: json.loads(data.rsplit(b"> ", 1)[1])
            assert result(opened) == result(preview) == {"left": 12, "top": 14, "width": 60, "height": 70}
            print(json.dumps({"version": version, "component": hashlib.sha256(component).hexdigest(),
                              "bytes": len(package), "permissions": info["manifest"]["capabilities"]}))
        square = "dev/square-1.0.tnp"
        manifest = json.loads(call("inspect", key, square))["manifest"]
        assert "manual-rectangle" not in manifest["capabilities"]
        call("preview", key, square, data=b"yes\n" + coords, ok=False)
        preview = call("preview", key, square, data=b"yes\n\n")
        call("install", key, square, "square", data=b"yes\n")
        call("open", key, "square", data=coords, ok=False)
        opened = call("open", key, "square", data=b"\n")
        assert result(opened) == result(preview) == {"left": 0, "top": 0, "width": 128, "height": 128}
        assert json.loads(opened.splitlines()[0]) == json.loads(preview.splitlines()[0])
        call("open", key, "1.3", data=b"120 120 20 20\n", ok=False)
        assert result(call("open", key, "1.4", data=b"120 120 20 20\n"))["width"] == 8
        (root / "1.4/approval").write_bytes((root / "1.3/approval").read_bytes())
        call("open", key, "1.4", data=coords, ok=False)
        call("open", key, "1.3", data=coords)


if __name__ == "__main__":
    from media.test import build, OUT
    build(ROOT, "tn-app", "files")
    build(HERE, "tn-worker", "restricted")
    trial(OUT / "release/tn-app")
