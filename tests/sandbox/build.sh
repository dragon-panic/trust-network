#!/bin/sh
# Run from the checkout. Installation and approval are separate decisions.
set -eu
cd "$(dirname "$0")/../.."
registry=$(cd "${CARGO_HOME:-$HOME/.cargo}/registry" && pwd -P)
mkdir -p target
cc -std=c11 -O2 -Wall -Wextra -Werror \
    "-DWORKSPACE=\"$(pwd -P)\"" "-DREGISTRY=\"$registry\"" \
    tests/sandbox/launcher.c -lseccomp -o target/tn-ipc-test
