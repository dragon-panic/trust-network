# A first Kerux screening

Mira publishes a four-second film. The film society and the library can list the same signed edition under their own catalog identities. A viewer can browse either catalog, bring an existing membership and start at the third second. The archive accounts for the encrypted bytes it dispatches. The clearer accrues a fee when the host and viewer attest to the same positions in the same request.

## Run a screening

Run these commands from the repository root on Linux. The fixture and headless playback check use FFmpeg with its MPEG-2 video, MP2 audio and HLS components. The Rust services use the same Cargo and libsodium dependencies as the file-sharing lab.

```sh
set -eu
cargo build --locked --release
k="$PWD/target/release/kerux"
t="$PWD/target/release/trust-share"
work=$(mktemp -d)
v="$work/village"
"$t" init "$v"
sh experiments/kerux/kerux-fixture.sh "$work/source"
id=$("$k" publish "$v" "$work/source/film.m3u8" 'Night screening' "$work/edition")
"$k" list "$v" catalog-a "$work/edition"
"$k" list "$v" catalog-b "$work/edition"
"$k" admit "$v" "$work/edition" reader --bytes 2000000 "$work/pass"
"$k" quote "$v/attachment.json" "$work/pass"
```

The admission above offers 2,000,000 ciphertext bytes at 10 picodollars per byte, equivalent to $0.01 per decimal GB. Its maximum accrual is $0.000020. Set `--picodollars-per-byte` when issuing a different offer. A rate of zero supports a sponsored delivery under the same access and capacity rules. The pass covers the creator charge. A deliberate replay of the media can incur another delivery charge.

```sh
attachment="$v/attachment.json"
viewer="$v/wallets/reader.json"
"$k" browse catalog-b "$attachment" "$viewer" -- "$k" serve-catalog "$v" catalog-b
"$k" open catalog-b "$id" "$work/listing" "$attachment" "$viewer" -- "$k" serve-catalog "$v" catalog-b
"$k" play --start 2 --count 1 "$work/listing" "$work/pass" "$work/receipts" "$attachment" "$viewer" \
  -- "$t" serve "$v" > "$work/third-second.ts"
cmp "$work/third-second.ts" "$work/source/cut-02.ts"
ffmpeg -v error -xerror -i "$work/third-second.ts" -map 0:v:0 -map 0:a:0 -f null -
"$k" reconcile "$work/pass" "$work/receipts" "$attachment" "$viewer" -- "$t" serve "$v" > "$work/bill.json"
"$k" reconcile "$work/pass" "$work/receipts" "$attachment" "$viewer" -- "$t" serve "$v" > "$work/bill-retry.json"
cmp "$work/bill.json" "$work/bill-retry.json"
```

To watch the whole cut on a desktop, pipe playback directly to FFplay. Each verified segment reaches the player before Kerux requests the next segment. Playback statistics go to stderr. The headless equivalent is to replace FFplay with `ffmpeg -v error -xerror -i pipe:0 -map 0:v:0 -map 0:a:0 -f null -`.

```sh
"$k" play "$work/listing" "$work/pass" "$work/receipts" "$attachment" "$viewer" \
  -- "$t" serve "$v" | ffplay -v error -autoexit -i pipe:0
```

The client inputs are its trusted public attachment, its own wallet, a signed listing, its pass and a transport command. The space after `--` accepts a local subprocess or an appropriate remote command. The fixture provisions the parties on one machine. Each catalog endpoint exposes only its chosen catalog identity. For existing file-sharing villages, create a fresh media village to provision both catalog roles. Existing file-sharing commands still accept their original attachments.

## Who owns each decision

| Party | Command and durable record | What a reader can establish |
| --- | --- | --- |
| Publisher | Packs media into encrypted CAS, obtains retention and deposits the share with its key service. Signs the title, ciphertext root, segment durations and byte lengths. | The edition reference identifies the exact signed bytes. The public listing contains the information needed to select an interval. |
| Catalog operator | Selects or withdraws an edition from its own event stream. Checks the selected publisher's directory and identity-data binding at admission. | An authenticated catalog lists its choices. The viewer checks the edition reference and publisher signature independently. Browse returns up to 32 rows per page and accepts an exclusive `--after` cursor. |
| Key service | Accepts a share from its authenticated publisher. Checks the presented Grant against publisher, viewer GUID, service, root and expiration before releasing it. | A fresh player can recover the key after the publisher goes offline. |
| Archive | The inventory owner grants one viewer a bounded delivery allowance tied to exact accounting terms. Each accepted signed batch commits one dispatch event, request reference and byte debit under the archive lock. | A copied pass, an ordinary unmetered read, a repeated batch or a batch exceeding the balance cannot spend that allowance. |
| Viewer and clearer | Viewer signs a salted commitment to a block list, verifies the hashes it receives and keeps both signed reports. Clearing matches report positions, accrues the host fee and returns a signed cumulative statement. | Retrying reconciliation preserves the amount. The clearing evidence carries an opaque membership reference, identities and quantities. The private address list, decryption key and film title stay with the parties using them. |

Listing and access have separate owners. `kerux unlist "$v" catalog-a "$id"` removes the film from the society's catalog; the library's copy remains usable. The executable exit test takes the first catalog wallet and Mira's signing wallet offline, then moves the library to an installation containing only its own wallet and journal. It uses the village's live identity and circuit-admission records and can still select and serve the same edition. To try a second publisher, the archive operator can grant Jo retention capacity with `kerux capacity "$v" jo --bytes 2000000`. Use `--publisher jo` with publish, list, admit and open. The operator and viewer each select the publisher they recognize. [Media scenarios](../../features/applications/media.feature)

## What changed in the primitives

**Range reads.** The CAS reader verifies the encrypted manifest once, plans the ciphertext blocks covering a logical byte range and reuses the boundary block shared by adjacent segments. Seeking can therefore skip earlier blocks. Index bytes and complete boundary blocks count toward delivery even when only part of their plaintext reaches the decoder. Existing callers use the same reader for whole-file reconstruction. [Object reader](../../capabilities/encrypted-objects/src/lib.rs) and [archive commands](../../services/archive/src/lib.rs)

**Metered batches.** An archive grant can now require a particular accounting authorization. A batch carries up to three content addresses to fit the existing bounded JSON transport. Checking the batch, checking the remaining allowance and recording the debit form one decision. A batch rejected for insufficient allowance spends zero. If the reply to a committed dispatch is lost, the archive has spent the bytes; a separately authorized new request is needed to send them again. The viewer retains matching evidence for verified batches received before a later failure. [Delivery and reconciliation](../../applications/kerux/src/media/meter.rs)

**Screening projections.** Signed screening terms can select the variable stored block lengths used by the lab archive. Older signed terms retain their fixed-block profile, serialized bytes and references. The media service uses the existing screening aggregate for matched fees. A filing can be replayed after a partial write. The statement is an accrual against the offer's byte ceiling. Collecting money, arbitration and royalty payouts are outside this playback path. The viewer can submit paired reports. The archive can also file its signed dispatch independently. A fee still requires the viewer’s acknowledgment. [Recovery and failover walkthrough](kerux-hardening.md) [Screening aggregate](../../services/metering/src/lib.rs)

## One measured screening

In a release-build run, FFmpeg decoded both the selected interval and the entire stream piped directly from the player. The selective run emitted 148,708 MPEG-TS bytes, used two signed batches and fetched 197,971 ciphertext bytes. The full four-second cut emitted 629,424 MPEG-TS bytes, used five signed batches and fetched 631,067 ciphertext bytes. The archive served four blocks for the seek and eleven for the full film, including the manifest in each case. Reconciliation of the seek produced the same signed statement on retry. Regenerating the film or encrypting a new edition can change the exact byte counts.

## First-cut limits

The importer accepts one local HLS VOD media playlist containing up to 512 independently decodable MPEG-TS segments and 16 MiB of media per edition. It checks the playlist, declared durations and TS packet framing. The publisher supplies correctly encoded, keyframe-aligned segments. The player supports seeking by zero-based segment number and streams one rendition to a standard decoder. Adaptive bitrate switching, live ingest and a browser player remain future work. The wire profile uses the reference lab's authenticated circuits and JSON claims.

Archive custody and membership run for up to seven days. A repeated publish to the same output recovers the original edition from the publisher's prepared upload. To publish a new edition or obtain a new retention term, use a fresh output path. The catalog's withdrawal affects discovery. Previously issued keys and already delivered copies stay with their holders.

```sh
cargo test --locked --offline --test spec -- --input features/applications/media.feature
cargo test --locked --offline --test archive_range
```

The service follows the Kerux split between publication, discovery, access and commercial evidence. The earlier experiments explain the batch size tradeoff and why this covered-membership offer can accrue delivery fees separately from creator compensation. [Kerux media functions](../../../kerux/docs/media-service-functions.md) · [Tracker](../../../kerux/docs/tracker.md) · [Earlier experiments](../experiments/kerux-experiments.md)
