#!/bin/sh
# Run from anywhere with the workspace dependencies cached.
set -eu
cd "$(dirname "$0")/../.."
python3 tests/architecture/check.py
python3 -B tests/architecture/test_connections.py
for package in trust-network trust-app-runtime trust-transit trust-service-host trust-file-inspection trust-identity trust-record-directory trust-payment trust-archive trust-archive-client trust-local-storage trust-custody trust-webm trust-media-delivery trust-swarm trust-calculator trust-share tn tn-agent tn-node trust-recovery; do
    cargo build --locked --offline -p "$package"
done
cargo build --locked --offline -p tn-app --features desktop
cargo build --locked --offline --bin trust-share
target=$(cargo metadata --locked --offline --no-deps --format-version 1 | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
"$target/debug/trust-share" init "$work/home" --calculator-only
manifest=tests/architecture/consumer/Cargo.toml
cargo build --locked --offline --manifest-path "$manifest" --target-dir "$target"
client="$target/debug/outside-client"
"$client" --publications
"$client" --private
"$client" --federation
"$client" --recovery
query() {
    "$client" "$work/home/attachment.json" "$work/home/wallets/$1.json" "$target/debug/trust-calculator" "$work/home"
}
test "$(query mira)" = 42
if query observer >"$work/denied" 2>&1; then
    echo "observer unexpectedly admitted" >&2
    exit 1
fi
grep -q 'circuit permission denied' "$work/denied"
echo "Outside client received 42 for Mira and an explicit refusal for the observer"
python3 tests/architecture/agent.py "$target/debug" "$client" "$work"
python3 tests/architecture/personas.py "$target/debug" "$client"
python3 tests/architecture/passwords.py "$target/debug" "$client"
