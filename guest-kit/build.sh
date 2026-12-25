#!/bin/sh
set -eu
cd "$(dirname "$0")"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
export RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}/registry/src=/cargo"
name=${1:-hello}
case "$name" in
    hello) module=tn_hello; set -- ;;
    errand) module=examples/errand; set -- --example errand ;;
    *) echo "usage: ./build.sh [hello|errand]" >&2; exit 2 ;;
esac
cargo build --release --offline --locked -p tn-hello --target wasm32-unknown-unknown "$@"
cargo run --offline --locked -p tn-pack -- \
    "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/$module.wasm" "$CARGO_TARGET_DIR/$name.wasm"
sha256sum "$CARGO_TARGET_DIR/$name.wasm"
