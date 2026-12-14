#!/bin/sh
# Assemble a desktop screening alongside the normal workspace build.
set -eu
cd "$(dirname "$0")/../.."
trial=experiments/local-applications
out=target/tn-player
build_release() {
    cargo build --release --locked --offline --target-dir "$out" "$@"
}
build_release -p tn-app --features media
build_release --manifest-path "$trial/Cargo.toml" -p tn-worker --features restricted
build_release --manifest-path "$trial/media/Cargo.toml" --features display
build_release -p kerux --example tn-source
install -m 755 "$out/release/examples/tn-source" "$out/release/tn-source"
cargo build --locked --offline --target-dir target -p trust-cli -p kerux
