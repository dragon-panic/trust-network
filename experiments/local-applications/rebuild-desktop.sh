#!/bin/sh
set -eu
cd "$(dirname "$0")"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/../../target/tn-guest}"
apps="sidebar shortcuts notes quill publisher caller resources sessions files viewer wave player screenings reader gazette crop-previous crop square panels"
../../applications/guest-kit/build.sh $apps
for app in $apps; do
    if [ "${1-}" = --update ]; then
        install -m 644 "$CARGO_TARGET_DIR/$app.wasm" ../../applications/guest-kit/fixtures/
    fi
    cmp "$CARGO_TARGET_DIR/$app.wasm" "../../applications/guest-kit/fixtures/$app.wasm"
done
python3 -B desktop_packages.py "$@"
