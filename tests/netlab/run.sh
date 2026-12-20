#!/bin/sh
# Run from a host terminal after installing the reviewed, fixed launchers.
set -eu
cd "$(dirname "$0")/../.."
launcher="$HOME/.local/bin/tn-net-test"
umask 077
out=$(mktemp -d)
printf 'Redacted reports in %s\n' "$out"

capture() {
    report=$1
    shift
    status=0
    "$@" > "$report" || status=$?
    printf '%s\n' "$status" > "$report.exit"
    return "$status"
}

run_trial() {
    printf '%s %s\n' "$1" "$2"
    file="$out/$1-$2.jsonl"
    capture "$file" "$launcher" "$1" "$2"
    if [ "$1" = probe ]; then
        python3 -B experiments/network/lab/check.py "$2" < "$file"
    else
        python3 -B experiments/network/lab/check.py "--$1" "$2" < "$file"
    fi
}

compare=false
notes=false
if [ "$#" -eq 0 ] || [ "$1" = --notes ]; then
    if [ "$#" -gt 0 ]; then
        [ "$#" -eq 1 ] || { echo '--notes requires all four paths' >&2; exit 2; }
        notes=true
    fi
    compare=true
    capture "$out/fifo.log" "$HOME/.local/bin/tn-ipc-test" spec features/network/devices.feature
    set -- veth tun tap mixed
fi
for medium in "$@"; do
    case "$medium" in
        veth|tun|tap)
            run_trial note "$medium"
            if ! "$notes"; then run_trial quic "$medium"; fi
            ;;
        mixed|*,*,*) ;;
        *) echo 'Expected veth, tun, tap, mixed or a comma-separated triple' >&2; exit 2 ;;
    esac
    if "$notes"; then continue; fi
    for trial in probe relay screen-a screen-b screen-exit race capacity; do
        run_trial "$trial" "$medium"
    done
done
if "$compare"; then
    python3 -B experiments/network/lab/check.py --compare "$out"
fi
