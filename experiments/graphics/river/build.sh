#!/bin/sh
# Invoke from the checkout root with the graphics kit's Wasm compiler.
set -eu
g=experiments/graphics
t=target/graphics
mkdir -p "$t"
sh "$g/kit/build.sh" "$g/river/river.rs" -o "$t/river.wasm"
sh "$g/kit/build.sh" "$g/river/river.rs" --cfg alternate -o "$t/alternate.wasm"
