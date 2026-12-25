#!/bin/sh
# As in tests/sandbox/retention-full.sh, Cargo appends the test executable
# to --ro-bind. Test arguments supply its private location and fixed filter.
set -eu
cd "$(dirname "$0")/../../.."
host=$(rustc -vV | sed -n 's/^host: //p')
runner='/usr/bin/bwrap --unshare-user --unshare-pid --unshare-ipc --unshare-uts --disable-userns --new-session --die-with-parent --cap-drop ALL --ro-bind /usr /usr --symlink usr/lib /lib --symlink usr/lib64 /lib64 --dev /dev --clearenv --size 262144 --tmpfs /small --setenv TMPDIR /small --chdir /small --ro-bind'
cargo test --locked --offline --release --lib --manifest-path experiments/graphics/Cargo.toml \
    --target-dir target/graphics --config "target.$host.runner='$runner'" -- /test /test \
    --exact offline::tests::full_filesystem_during_download --ignored
