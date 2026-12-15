#!/bin/sh
# Install the trusted hosts alongside the participant, agent and service binaries.
set -eu
cd "$(dirname "$0")/../.."
trial=experiments/local-applications
build() {
    cargo build --release --locked --offline --target-dir target/tn-files "$@"
}
build -p tn-app --features files -p tn -p tn-agent -p tn-node
build --manifest-path "$trial/Cargo.toml" -p tn-worker --features restricted
build --manifest-path "$trial/media/Cargo.toml" --features display
