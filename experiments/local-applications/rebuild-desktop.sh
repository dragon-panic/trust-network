#!/bin/sh
set -eu
cd "$(dirname "$0")"
case "$(rustc --version)" in
  'rustc 1.89.0 '*) ;;
  *) echo 'Use Rust 1.89.0 with the wasm32-unknown-unknown target' >&2; exit 1;;
esac
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/../../target/tn-guest}"
export RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}/registry/src=/cargo"
for app in sidebar shortcuts notes quill publisher caller resources sessions; do
    if [ "$app" = sessions ]; then
        cargo build --release --offline --locked -p tn-sessions --target wasm32-unknown-unknown
        module=tn_sessions
    else
        cargo build --release --offline --locked -p tn-desktop-fixture --features "$app" --target wasm32-unknown-unknown
        module=tn_desktop_fixture
    fi
    cargo run --offline --locked -p tn-pack -- "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/$module.wasm" "$CARGO_TARGET_DIR/$app.wasm"
    if [ "${1-}" = --update ]; then
        install -m 644 "$CARGO_TARGET_DIR/$app.wasm" fixtures/
    fi
    cmp "$CARGO_TARGET_DIR/$app.wasm" "fixtures/$app.wasm"
done
python3 -B desktop_packages.py "$@"
