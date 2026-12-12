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
