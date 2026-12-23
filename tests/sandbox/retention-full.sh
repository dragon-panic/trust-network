#!/bin/sh
# Run each socket-free storage test with its own 256 KiB filesystem.
set -eu
cd "$(dirname "$0")/../.."
host=$(rustc -vV | sed -n 's/^host: //p')
runner='/usr/bin/bwrap --unshare-user --unshare-pid --unshare-ipc --unshare-uts --disable-userns --new-session --die-with-parent --cap-drop ALL --ro-bind /usr /usr --symlink usr/lib /lib --symlink usr/lib64 /lib64 --dev /dev --clearenv --size 262144 --tmpfs /small --setenv TMPDIR /small --chdir /small --ro-bind'
# Cargo appends the path to the compiled test executable. Bind it read-only
# and pass the destination, executable name and fixed filter as test arguments.
cargo test --locked --offline -p trust-identity --lib \
    --config "target.$host.runner='$runner'" -- /test /test --exact \
    collections::contributions::retention::tests::full_filesystem --ignored
cargo test --locked --offline -p trust-local-storage --lib \
    --config "target.$host.runner='$runner'" -- /test /test --exact \
    tests::release_switch_on_full_filesystem --ignored
