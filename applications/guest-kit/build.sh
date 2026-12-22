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
    if [ "$app" = crop-previous ] || [ "$app" = crop ]; then
        extra=""
        if [ "$app" = crop ]; then extra="--features clip"; fi
        cargo build --release --offline --locked -p tn-crop --target wasm32-unknown-unknown $extra
        module=tn_crop
    elif [ "$app" = square ] || [ "$app" = panels ]; then
        cargo build --release --offline --locked -p "tn-$app" --target wasm32-unknown-unknown
        module="tn_$app"
    elif [ "$app" = sessions ]; then
        cargo build --release --offline --locked -p tn-sessions --target wasm32-unknown-unknown
        module=tn_sessions
    else
        cargo build --release --offline --locked -p tn-desktop-fixture --features "$app" --target wasm32-unknown-unknown
        module=tn_desktop_fixture
    fi
    cargo run --offline --locked -p tn-pack -- "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/$module.wasm" "$CARGO_TARGET_DIR/$app.wasm"
    sha256sum "$CARGO_TARGET_DIR/$app.wasm"
done
