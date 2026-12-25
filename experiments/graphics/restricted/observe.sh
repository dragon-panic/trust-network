#!/bin/sh
# Build only a timing sibling. Leave the stock worker and its target directory alone.
set -eu
out="$PWD/target/graphics/observer"
mkdir -p "$out"
tmp=$(mktemp -d "$out/build.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
ln -s "$PWD/crates" "$tmp/crates"
ln -s "$PWD/guest-kit" "$tmp/guest-kit"
linux=runtime/tn-app/linux
mkdir -p "$tmp/$linux/worker"
cp "$linux/policy.c" "$tmp/$linux/"
cp -R "$linux/worker/Cargo.toml" "$linux/worker/Cargo.lock" "$linux/worker/build.rs" "$linux/worker/src" "$tmp/$linux/worker/"
patch --batch --forward -d "$tmp/$linux/worker" -p0 -F0 < experiments/graphics/restricted/timing.patch
if [ "${1:-}" = --resident ]; then
    patch --batch --forward -d "$tmp/$linux/worker" -p0 -F0 < experiments/resources/resident.patch
fi
cargo build --locked --offline --release --manifest-path "$tmp/$linux/worker/Cargo.toml" --target-dir "$out"
