# trust-share

The file-sharing application publishes an encrypted file for a named reader, arranges an inspection and collects signed evidence of delivery and payment. This package builds the library. Build the [command-line wrapper](../../tools/trust-cli) with `cargo build --locked -p trust-cli`.

Start with the [transfer walkthrough](../../README.md#run-a-transfer). The local examples below use `bin` and `work` from that walkthrough.

## Publish and retry

[`sharing::publish`](src/sharing.rs) prepares an upload in the lab’s `outbox/` before asking any provider to commit. The ticket path identifies that upload. After an interruption, repeat `share` with the same source, recipient and ticket path. A different file at the same ticket path causes a conflict.

The [file format](../../capabilities/encrypted-objects) accepts up to 16 MiB in 64 KiB plaintext chunks. The publisher has one day to retry and the reader seven days to collect. The archive gives the runner and reader separate retrieval allowances, each covering three transfers of the encrypted inventory. A lost reply still spends the dispatched bytes.

The inspection offer reserves two credits per started KiB with a minimum reservation of 120 credits. The runner reports the actual input size and digest. After a matching pickup, the custodian pays for the inspected KiB and releases any surplus. An empty file releases the entire reservation.

## Audit a block

```sh
"$bin" audit "$work/village" "$work/ticket.json"
"$bin" status "$work/village"
```

Mira signs the sample address, observed digest, byte count and deadline outcome. The archive deducts the sample’s ciphertext length from a separate allowance of 65,576 bytes. Check `archive.audit_bytes` in the status output. An audit leaves the runner’s fee alone.

## Audit without the private ticket

Mira keeps the decryption key. Her `prepare-audit` command verifies the ticket and writes just the archive's signed inventory to a file and to her IDS. It grants the auditor a read on that item and a separate ciphertext allowance at the archive. The command prints the digest of the signed inventory. Repeating the same preparation recovers the same grants and preserves usage.

Run from the repository root after [setup](../../README.md#build-and-test-on-linux). Each `sample` invocation receives a trusted public attachment, the auditor's own wallet, a count, a deadline and one source. The command after `--` runs on the provider side. In the lab both sides share a machine.

```sh
cargo build --locked --offline -p trust-cli
bin=target/debug/trust-share
work=$(mktemp -d)
v="$work/village"
"$bin" init "$v"
printf 'Friday screening\n' >"$work/film"
"$bin" share "$v" "$work/film" "$work/ticket.json" --to reader
key=$("$bin" prepare-audit "$v" "$work/ticket.json" "$work/inventory.json" --bytes 131152)
"$bin" status "$v"
"$bin" actions cas/retention/1
sample_inventory() {
    "$bin" sample "$v/attachment.json" "$v/wallets/auditor.json" \
        --count 1 --deadline "$(( $(date +%s) + 60 ))" "$@" -- "$bin" serve "$v"
}
sample_inventory --file "$work/inventory.json" >"$work/file-report"
sample_inventory --ids "$key" >"$work/ids-report"
"$bin" status "$v"
python3 - "$work/file-report" "$work/ids-report" <<'PY'
import json, sys
a,b = [json.load(open(path))["body"] for path in sys.argv[1:]]
assert a["inventory"] == b["inventory"]
assert all(r["samples"][0]["outcome"] == "Matched" for r in (a,b))
print("Sampled", sum(r["samples"][0]["bytes"] for r in (a,b)), "ciphertext bytes")
PY
```

The local menu lists `SampleInventory` without opening a circuit. Each sample may choose a different encrypted block. Compare the two status reports. Only `archive.audit_bytes` increases, by the total printed at the end. The [acceptance test](../../tests/acceptance/resource_actions.rs) removes the ticket before sampling and checks both report signatures against the auditor's credential. A report can also record a late reply, a wrong digest or no reply. [Archive charging rules](../../docs/services/archive.md#audit-a-selected-inventory) apply to committed dispatches even when a reply is lost.

## Collect from another machine

`fetch` selects a named wallet from the lab and starts a local provider process. An independent [reader](src/reader.rs) uses `receive` with its own wallet, the private ticket and a trusted copy of the public attachment. The command after `--` carries the provider’s standard input and output. This SSH example assumes `trust-share` is on the executable path on both machines and the host has a village at `/srv/village`.

```sh
trust-share receive attachment.json reader-wallet.json ticket.json copy.bin \
  --receipt receipt.json -- ssh village.example trust-share serve /srv/village
```

Keep the ticket private. It contains the decryption key. The authorized inspection worker also receives the share. The archive serves ciphertext by address. The reader checks the file against the signed inspection result, writes the destination and acknowledges pickup. A matching destination can be reused on retry. Different contents cause a conflict.

The receipt contains identifiers, terms, usage, a plaintext digest and signed observations. Run `trust-share verify attachment.json receipt.json` to check it offline. To retrieve the same file from a replacement host, configure a [replica route](src/replica.rs) with `--archive-route`. The [host change example](../../README.md#change-archive-hosts) exercises that path.

## Check the application

Run from the workspace root. The [file-sharing scenarios](../../features/applications/file_sharing.feature) include an independent reader, denied pickup, a lost reply and an interrupted upload.

```sh
cargo check -p trust-share --all-targets
cargo test --locked --test spec -- --input features/applications/file_sharing.feature
```

[Source](src/lib.rs) · [Test guide](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
