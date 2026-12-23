#!/bin/sh
set -eu
cd "$(dirname "$0")"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
export RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}/registry/src=/cargo"
cargo build --release --offline --locked -p tn-hello --target wasm32-unknown-unknown
cargo run --offline --locked -p tn-pack -- "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/tn_hello.wasm" "$CARGO_TARGET_DIR/hello.wasm"
sha256sum "$CARGO_TARGET_DIR/hello.wasm"
