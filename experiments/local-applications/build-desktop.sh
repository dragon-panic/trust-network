#!/bin/sh
set -eu
cd "$(dirname "$0")/../.."
cargo build --release --locked --offline --target-dir target/tn-desktop -p tn-app --features desktop
cargo build --release --locked --offline --target-dir target/tn-desktop \
    --manifest-path experiments/local-applications/Cargo.toml -p tn-worker --features restricted
