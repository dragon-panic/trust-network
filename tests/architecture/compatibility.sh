#!/bin/sh
# Compare two built releases without writing to any existing installation.
set -eu
old=${1:?expected a directory containing the earlier trust-share and kerux executables}
new=${2:?expected a directory containing the current executables}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

compare_help() {
    name=$1
    shift
    "$old/$name" "$@" --help > "$work/old.help"
    "$new/$name" "$@" --help > "$work/new.help"
    cmp "$work/old.help" "$work/new.help"
}
compare_help kerux
compare_help kerux operator
compare_help trust-share
compare_help trust-share cas
compare_help trust-share swarm

round_trip() {
    first=$1/trust-share
    second=$2/trust-share
    dir=$work/$3
    mkdir "$dir"
    "$first" init "$dir/net"
    dd if=/dev/urandom of="$dir/source" bs=1024 count=45 status=none
    "$first" share "$dir/net" "$dir/source" "$dir/ticket" --to reader
    "$second" fetch "$dir/net" "$dir/ticket" "$dir/copy" --as reader --receipt "$dir/receipt"
    cmp "$dir/source" "$dir/copy"
    "$first" verify "$dir/net/attachment.json" "$dir/receipt"
    "$first" status "$dir/net" > "$dir/status"
    "$second" status "$dir/net" > "$dir/reopened"
    cmp "$dir/status" "$dir/reopened"
    "$first" fetch "$dir/net" "$dir/ticket" "$dir/copy" --as reader --receipt "$dir/receipt"
    "$second" status "$dir/net" > "$dir/retried"
    cmp "$dir/status" "$dir/retried"
}
round_trip "$old" "$new" forward
round_trip "$new" "$old" reverse
