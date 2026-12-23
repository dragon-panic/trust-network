#!/bin/sh
set -eu
cd "$(dirname "$0")"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
apps=$(python3 -c 'import tomllib; print(*tomllib.load(open("Cargo.toml", "rb"))["workspace"]["members"], "crop-previous")')
./build.sh $apps
for app in $apps; do
    if [ "${1-}" = --update ]; then
        install -m 644 "$CARGO_TARGET_DIR/$app.wasm" fixtures/
    fi
    cmp "$CARGO_TARGET_DIR/$app.wasm" "fixtures/$app.wasm"
done
python3 -B ../tests/fixtures/applications/desktop_packages.py "$@"
