#!/bin/sh
# Share dependencies, preserve both test binaries and leave the original
# graphics observer at its normal path after the build.
set -eu
out=target/graphics/observer
sh experiments/graphics/restricted/observe.sh --resident
cp "$out/release/tn-worker" "$out/resident"
sh experiments/graphics/restricted/observe.sh
