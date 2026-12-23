# A four-second Archive screening

This exercise uses the [test service fixture](../../tests/fixtures) and disposable homes. To publish your own recording, use [Publisher](../applications/tn-app.md#publish-a-post-and-a-recording-together).

The lab role named `archive` here runs the [metered screening service](../../capabilities/transfer/src/meter/). Its viewer allowance, orders and dispatch journal belong to the screening. The independent [Archive block market](../services/archive.md) sells ciphertext by hash.

Mira publishes a four-second film. The film society and the library can list the same signed edition under their own catalog identities. A viewer can browse either catalog, bring an existing membership and start at the third second. The archive accounts for the encrypted bytes it dispatches. The clearer accrues a fee when the host and viewer attest to the same positions in the same request.

## Run a screening

Run these commands from the repository root on Linux. The fixture needs Python 3, FFmpeg with libaom-av1 and libopus encoders, the segment muxer and WebM support. The checks use FFprobe and FFmpeg with AV1 and Opus decoding. The Rust services use the same Cargo and libsodium dependencies as the file-sharing lab.

```sh
set -eu
cargo build --locked --release --features trust-tests/service-fixtures
k="$PWD/target/release/service-fixture"
t="$PWD/target/release/trust-share"
work=$(mktemp -d)
v="$work/village"
"$t" init "$v"
sh tests/media/short.sh "$work/source"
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
  -- "$t" serve "$v" > "$work/third-second.webm"
cmp "$work/third-second.webm" "$work/source/cut-02.webm"
ffmpeg -v error -xerror -i "$work/third-second.webm" -map 0:v:0 -map 0:a:0 -f null -
"$k" reconcile "$work/pass" "$work/receipts" "$attachment" "$viewer" -- "$t" serve "$v" > "$work/bill.json"
"$k" reconcile "$work/pass" "$work/receipts" "$attachment" "$viewer" -- "$t" serve "$v" > "$work/bill-retry.json"
cmp "$work/bill.json" "$work/bill-retry.json"
```

For this locally generated test film, pipe playback to FFplay on a desktop. These commands run ordinary native decoders with your account permissions. Use only trusted fixtures here. The desktop has its own isolated decoder. Each verified segment reaches the player before the service fixture requests the next segment. Playback statistics go to stderr. The headless equivalent is to replace FFplay with `ffmpeg -v error -xerror -i pipe:0 -map 0:v:0 -map 0:a:0 -f null -`.

```sh
"$k" play "$work/listing" "$work/pass" "$work/receipts" "$attachment" "$viewer" \
  -- "$t" serve "$v" | ffplay -v error -autoexit -i pipe:0
```

The client inputs are its trusted public attachment, its own wallet, a signed listing, its pass and a transport command. The space after `--` accepts a local subprocess or an appropriate remote command. The fixture provisions the parties on one machine. Each catalog endpoint exposes only its chosen catalog identity. Use a full village for this example. A calculator-only installation lacks both catalog roles.

## Who owns each decision

| Party | Command and durable record | What a reader can establish |
| --- | --- | --- |
| Publisher | Packs media into encrypted CAS, obtains retention and deposits the share with its key service. Signs the title, ciphertext root, segment durations and byte lengths. | The edition reference identifies the exact signed bytes. The public listing contains the information needed to select an interval. |
| Catalog operator | Selects or withdraws an edition from its own event stream. Checks the selected publisher's directory and identity-data binding at admission. | An authenticated catalog lists its choices. The viewer checks the edition reference and publisher signature independently. Browse returns up to 32 rows per page and accepts an exclusive `--after` cursor. |
| Key service | Accepts a share from its authenticated publisher. Checks the presented Grant against publisher, viewer GUID, service, root and expiration before releasing it. | A fresh player can recover the key after the publisher goes offline. |
| Metered provider | The inventory owner grants one viewer a bounded delivery allowance tied to exact accounting terms. Each accepted signed batch commits one dispatch event, request reference and byte debit under the archive lock. | A copied pass, an ordinary unmetered read, a repeated batch or a batch exceeding the balance cannot spend that allowance. |
| Viewer and clearer | Viewer signs a salted commitment to a block list, verifies the hashes it receives and keeps both signed reports. Clearing matches report positions, accrues the host fee and returns a signed cumulative statement. | Retrying reconciliation preserves the amount. The clearing evidence carries an opaque membership reference, identities and quantities. The private address list, decryption key and film title stay with the parties using them. |

Listing and access have separate owners. `service-fixture unlist "$v" catalog-a "$id"` removes the film from the society's catalog. The library's copy remains usable. The executable exit test takes the first catalog wallet and Mira's signing wallet offline, then moves the library to an installation containing only its own wallet and journal. It uses the village's live identity and circuit-admission records and can still select and serve the same edition.

To try a second publisher, the archive operator can grant Jo retention capacity with `service-fixture capacity "$v" jo --bytes 2000000`. The first assignment uses `--expected 0` by default and prints `1`. Repeat the same command to recover its result. To change Jo's limit, pass the last accepted [capacity revision](../../services/archive/README.md) with `--expected`. Use `--publisher jo` with publish, list, admit and open. The operator and viewer each select the publisher they recognize. [Media scenarios](../../features/applications/media.feature)

## How playback spends the allowance

**Range reads.** The CAS reader verifies the encrypted manifest once, plans the ciphertext blocks covering a logical byte range and reuses the boundary block shared by adjacent segments. Seeking can therefore skip earlier blocks. Index bytes and complete boundary blocks count toward delivery even when only part of their plaintext reaches the decoder. The file-sharing client uses the same reader for whole-file reconstruction. [Object reader](../../capabilities/encrypted-objects/src/lib.rs) and [archive commands](../../services/archive/src/lib.rs)

**Metered batches.** A screening grant can require a particular accounting authorization. A batch carries up to three content addresses to fit the 1 MiB frame limit. Checking the batch, checking the remaining allowance and recording the debit form one decision. A batch rejected for insufficient allowance spends zero. If the reply to a committed dispatch is lost, the archive has spent the bytes. Sending them again requires a separately authorized request. The viewer retains matching evidence for verified batches received before a later failure. [Delivery and reconciliation](../../capabilities/media-delivery/src/meter.rs)

**Screening projections.** Signed screening terms can select the variable stored block lengths used by the lab archive. An omitted block profile means fixed-size blocks. Keep that field absent when serializing those terms to preserve the signed bytes and references. The screening aggregate matches fees. A filing can be replayed after a partial write. The statement is an accrual against the offer's byte ceiling. Collecting money, arbitration and royalty payouts are outside this playback path. The viewer can submit paired reports. The archive can also file its signed dispatch independently. A fee still requires the viewer’s acknowledgment. [Recovery and failover walkthrough](media-hardening.md) [Screening aggregate](../../services/metering/src/lib.rs)

## Prepare a local film

For a trusted local recording with video and sound, run the [publisher helper](../../tests/media/webm.py) on the publisher’s machine. Give it an input file and a new directory. It calls native FFmpeg and FFprobe with your account permissions. Keep it outside the application runner. Use the resulting `film.m3u8` with either `service-fixture publish` or `service-fixture index`.

```sh
python3 tests/media/webm.py recording.mp4 screening
ffprobe -v error -show_entries stream=codec_name,pix_fmt screening/film.webm
```

The helper selects the first video and audio tracks, converts to 25 fps and 48 kHz stereo and requests keyframes every two seconds. It writes a continuous preview and separate cuts. Allow disk space for both. The helper targets short films with matching audio and video durations. There is one rendition, no subtitles, and a maximum of 512 cuts. No application server is involved.

## WebM cut format

The publisher signs the archive edition under `media/archive-webm-av1-opus/1`. The [indexed edition](media-indexed.md) uses `media/indexed-webm-av1-opus/1`. Both expect a local extended M3U list of standalone WebM cuts. The list is a publication input. It has no remote URLs or player commands. The service fixture uses the signed edition for retrieval.

```text
#EXTM3U
#EXT-X-INDEPENDENT-SEGMENTS
#EXTINF:2,
cut-00.webm
#EXTINF:2,
cut-01.webm
#EXT-X-ENDLIST
```

Each cut starts with the same initialization bytes, at most 64 KiB. Use an EBML header with document type `webm`, an unknown-length Segment with size byte `ff`, Info without Duration and exactly two TrackEntry elements in Tracks. Put AV1 Main 8-bit 4:2:0 video first and Opus audio second. Include the AV1 configuration record and Opus identification header. Follow with one or more definite-length Clusters on the original timeline. Each cut must start at a video keyframe. Omit per-file indexes and tags. The [fixture generator](../../tests/media/webm.py) makes the cuts from one continuous encode, keeping audio packet timing intact.

The [importer](../../capabilities/webm/src/playlist.rs) checks local filenames, declared durations, framing, codec declarations and identical initialization. It does not decode frames, verify keyframes or measure timestamps. Playback checks framing again after decryption. The signed lengths cover whole stored cuts, including every copy of the header. A fresh seek includes initialization. Continuing playback emits only the following clusters. Compare the result with `source/film.webm`. The `media_bytes` statistic counts emitted bytes. Delivery fees use the separate ciphertext count.

## Archive playback limits

The importer accepts up to 512 cuts and 16 MiB of stored media per archive edition. The publisher supplies correctly encoded, keyframe-aligned segments. The player supports seeking by zero-based segment number and streams one rendition to a standard decoder. Use [indexed playback](media-indexed.md) for films larger than 16 MiB. The wire profile uses the reference lab's authenticated circuits and JSON claims.

Archive custody and membership run for up to seven days. A repeated publish to the same output recovers the original edition from the publisher's prepared upload. To publish a new edition or obtain a new retention term, use a fresh output path. The catalog's withdrawal affects discovery. Previously issued keys and already delivered copies stay with their holders.

```sh
cargo test --locked --offline --test spec -- --input features/applications/media.feature
cargo test --locked --offline --test archive_range
```

For the signed orders, referral rules and cost of batching, see the [screening experiments](../experiments/kerux-experiments.md). For paid household delivery and posted credits, see [indexed membership](media-indexed.md#buy-access-and-play-from-households).
