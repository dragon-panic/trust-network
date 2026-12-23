#!/bin/sh
set -eu
cd "$(dirname "$0")"
case "$(rustc --version)" in
  'rustc 1.89.0 '*) ;;
  *) echo 'Use Rust 1.89.0 with the wasm32-unknown-unknown target' >&2; exit 1;;
esac
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
export RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}/registry/src=/cargo"
if [ "$#" -eq 0 ]; then set -- notes caller; fi
for app do
    package="$app"
    if [ "$app" = crop-previous ]; then package=crop; fi
    if [ "$app" = crop ]; then
        cargo build --release --offline --locked -p tn-crop --target wasm32-unknown-unknown --features clip
    else
        cargo build --release --offline --locked -p "tn-$package" --target wasm32-unknown-unknown
    fi
    cargo run --manifest-path ../guest-kit/Cargo.toml --offline --locked -p tn-pack -- \
        "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/tn_$package.wasm" "$CARGO_TARGET_DIR/$app.wasm"
    sha256sum "$CARGO_TARGET_DIR/$app.wasm"
done
