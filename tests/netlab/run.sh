#!/bin/sh
# Run from a host terminal after installing the reviewed, fixed launcher.
set -eu
cd "$(dirname "$0")/../.."
launcher="$HOME/.local/bin/tn-net-test"
if [ ! -x "$launcher" ]; then
    echo 'Install tn-net-test as described in tests/netlab/README.md' >&2
    exit 1
fi
umask 077
out=$(mktemp -d)
printf 'Redacted reports in %s\n' "$out"
cargo build --offline --locked -p tn -p tn-agent -p tn-node
cargo build --offline --locked -p trust-tests --example direct-link --example note-reader \
      --example live-relay --example workshop-screen
run_trial() {
    printf '%s %s\n' "$1" "$2"
    file="$out/$1-$2.jsonl"
    "$launcher" "$1" "$2" > "$file"
    if [ "$1" = probe ]; then
        python3 experiments/network/lab/check.py "$2" < "$file"
    else
        python3 experiments/network/lab/check.py "--$1" "$2" < "$file"
    fi
}
if [ "$#" -eq 0 ]; then
    set -- veth tun tap mixed
fi
for medium in "$@"; do
    case "$medium" in
        veth|tun|tap)
            run_trial quic "$medium"
            run_trial note "$medium"
            ;;
        mixed|*,*,*) ;;
        *) echo 'Expected veth, tun, tap, mixed or a comma-separated triple' >&2; exit 2 ;;
    esac
    for trial in probe relay screen-a screen-b screen-exit race capacity; do
        run_trial "$trial" "$medium"
    done
done
