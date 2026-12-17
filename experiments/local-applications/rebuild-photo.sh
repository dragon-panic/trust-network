#!/bin/sh
set -eu
cd "$(dirname "$0")"
case "$(rustc --version)" in
  'rustc 1.89.0 '*) ;;
  *) echo 'Use Rust 1.89.0 with the wasm32-unknown-unknown target' >&2; exit 1;;
esac
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/../../target/tn-guest}"
export RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}/registry/src=/cargo --remap-path-prefix=$PWD=/src"
build_guest() {
    app=$1
    package=$2
    shift 2
    cargo build --release --offline --locked -p tn-"$package" --target wasm32-unknown-unknown "$@"
    cargo run --offline --locked -p tn-pack -- "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/tn_${package}.wasm" "$CARGO_TARGET_DIR/$app.wasm"
    if [ "$update" = --update ]; then
        install -m 644 "$CARGO_TARGET_DIR/$app.wasm" fixtures/
        sha256sum "fixtures/$app.wasm" > "fixtures/$app.sha256"
    fi
    cmp "$CARGO_TARGET_DIR/$app.wasm" "fixtures/$app.wasm"
    sha256sum -c "fixtures/$app.sha256"
}
update=${1-}
build_guest crop-1.3 crop
build_guest crop-1.4 crop --features clip
build_guest square-1.0 square
build_guest estimator-1.0 estimator
