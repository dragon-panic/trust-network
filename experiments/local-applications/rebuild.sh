#!/bin/sh
# Regenerate using the pinned compiler. By default, compare without modifying fixtures.
set -eu
cd "$(dirname "$0")"
case "$(rustc --version)" in
    'rustc 1.89.0 '*) ;;
    *) echo 'Use the official Rust 1.89.0 toolchain with wasm32-unknown-unknown' >&2; exit 1 ;;
esac
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/../../target/tn-guest}"
export RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}/registry/src=/cargo"
module="$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/tn_list.wasm"
cargo build --release --offline --locked -p tn-list --target wasm32-unknown-unknown
cargo run --offline --locked -p tn-pack -- "$module" "$CARGO_TARGET_DIR/list.wasm"
cargo build --release --offline --locked -p tn-list --target wasm32-unknown-unknown --features interpreter
install -m 644 "$module" "$CARGO_TARGET_DIR/list-core.wasm"
cargo build --release --offline --locked -p tn-screening --target wasm32-unknown-unknown
cargo run --offline --locked -p tn-pack -- "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/tn_screening.wasm" "$CARGO_TARGET_DIR/screening.wasm"
if [ "${1-}" = --update ]; then
    install -m 644 "$CARGO_TARGET_DIR/screening.wasm" fixtures/
    sha256sum fixtures/screening.wasm > fixtures/screening.sha256
    install -m 644 "$CARGO_TARGET_DIR/list.wasm" "$CARGO_TARGET_DIR/list-core.wasm" fixtures/
    sha256sum fixtures/list.wasm fixtures/list-core.wasm > fixtures/list.sha256
fi
cmp "$CARGO_TARGET_DIR/list.wasm" fixtures/list.wasm
cmp "$CARGO_TARGET_DIR/list-core.wasm" fixtures/list-core.wasm
cmp "$CARGO_TARGET_DIR/screening.wasm" fixtures/screening.wasm
sha256sum -c fixtures/list.sha256 fixtures/screening.sha256
