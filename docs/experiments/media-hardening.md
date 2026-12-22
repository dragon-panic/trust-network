# Screening recovery and archive exit

This exercise uses the [test service fixture](../../tests/fixtures) and disposable homes. To publish your own recording, use [Publisher](../applications/tn-app.md#publish-a-post-and-a-recording-together).

The lab role named `archive` here runs the [metered screening service](../../capabilities/transfer/src/meter/). Its viewer allowance, orders and dispatch journal belong to the screening. The independent [Archive block market](../services/archive.md) sells ciphertext by hash.

A final batch can consume the last byte at the archive while earning a fee of zero. The archive commits its debit before replying. The viewer signs only after verifying the ciphertext, and clearing accrues a fee when the two reports match. A lost reply leaves those three parties with different, legitimate records. The player keeps its signed order before sending it and its signed receipt before emitting the segment. After a restart, `service-fixture status` combines evidence from three sources.

| Field | Who can establish it |
| --- | --- |
| `archive.body.dispatched_bytes` | The archive sums committed dispatches for this viewer, edition root and authorization, including dispatches whose replies disappeared. |
| `archive.body.spendable_bytes` | The metered service checks the current grant, its term, the caller's credential and previous debits. Withdrawal or a superseded spending credential can reduce this to zero. |
| `locally_acknowledged_bytes` | The viewer counts distinct signed receipts in the supplied local journal. A copied receipt counts once. |
| `clearing.body.matched_bytes` and `accrued_picodollars` | The clearer signs the cumulative match and fee. Its `remaining_bytes` describes the unused clearing allowance. |

The viewer queries each service separately. Another viewer process can spend an allowance after the query. The archive checks the actual balance again under its stream lock on every dispatch. After an ambiguous paid order, a new play using that journal requires the viewer's explicit fee ceiling. The player compares the ceiling with the maximum fee for the entire signed offer. The journal keeps an unacknowledged original order even after a fresh delivery succeeds.

## Recover progress during an outage

`service-fixture status` checks local evidence first and probes the archive and clearer concurrently. Each probe uses GNU coreutils `timeout` with a three-second deadline and a one-second termination grace period. The command can succeed with partial information. Check `observations` for the source ID, observation time and outcome. A missing balance is JSON `null`. The outcomes are `verified`, `unavailable`, `refused`, `invalid` and `stale`. This local profile treats a signed archive timestamp more than five seconds away from the client clock as stale. The clearer’s cumulative statement has no timestamp, so its observation time records the fresh query.

`pending_orders` lists orders without durable signed receipts. `unconfirmed_filings` lists receipts for which this journal lacks confirmation from the clearer. A lost reply can leave a filing on that list after the fee has accrued. Reconciliation submits the same evidence again. The signed archive balance determines the current `retry_upper_bound_picodollars` for all remaining delivery. This value stays unknown while the archive is unavailable. The offer ceiling used for consent remains separate.

To try a file resume, use the variables from the [short screening](media-streaming.md#run-a-screening) after opening the listing. Start with a fresh destination.

```sh
"$k" play --output "$work/movie.webm" --count 1 "$work/listing" "$work/pass" "$work/receipts" "$attachment" "$viewer" -- "$t" serve "$v"
"$k" status "$work/pass" "$work/receipts" "$attachment" "$viewer" -- "$t" serve "$v"
"$k" play --output "$work/movie.webm" --resume "$work/listing" "$work/pass" "$work/receipts" "$attachment" "$viewer" -- "$t" serve "$v"
cmp "$work/source/film.webm" "$work/movie.webm"
```

Each checkpoint records the edition, first and next segment, output byte count and whether a write began without a recorded completion. File resume checks the original file identity and prefix digest before removing the uncommitted tail. Keep the same receipt directory and output path. A pipe has one cursor per viewer and root in that directory. Use a separate directory for independent pipe sessions. With `--resume` the player warns if the receiving application might see the interrupted segment twice. Output progress cannot establish what someone watched. Resuming the archive profile can incur fresh delivery charges.

The archive keeps the signed offer and commits the viewer’s signed order with each dispatch. `service-fixture file-dispatches` uses the archive operator’s wallet and journal to send the clearer the order, positions and quantities. The archive needs circuit permission to reach the clearer, which the full lab grants at setup. The viewer’s wallet and pass can be offline. Refiling the same evidence returns the same signed filing.

A dispatch containing only an order reference counts toward spend. The archive lists that reference in `missing_legacy_orders` and files the other complete reports. The viewer can file the missing evidence from its own journal.

## Reproduce a lost reply and finish the cut at another archive

Run these blocks in one Bash shell from the checkout. They use a fresh village, FFmpeg, Python 3 and the release binaries. The relay drops one encrypted archive reply after the archive answers. The two catalogs play no part in setting either host's price.

```sh
set -eu
cargo build --locked --offline --release --features trust-tests/service-fixtures
k="${CARGO_TARGET_DIR:-$PWD/target}/release/service-fixture"
t="${CARGO_TARGET_DIR:-$PWD/target}/release/trust-share"
work=$(mktemp -d)
v="$work/village"
a="$v/attachment.json"
wallet="$v/wallets/reader.json"
pass="$work/primary"
book="$work/receipts"
cut="$work/edition"
"$t" init "$v"
sh tests/media/short.sh "$work/source"
"$k" publish "$v" "$work/source/film.m3u8" 'Night screening' "$cut"
"$k" admit "$v" "$cut" reader --bytes 2000000 "$pass"
if "$k" play "$cut" "$pass" "$book" "$a" "$wallet" -- \
  python3 tests/media/link.py --drop-role archive "$a" "$t" serve "$v" > "$work/interrupted.webm"
then exit 1
fi
test ! -s "$work/interrupted.webm"
"$k" file-dispatches "$v" -- "$t" serve "$v" > "$work/archive-filing.json"
"$k" status "$pass" "$book" "$a" "$wallet" -- "$t" serve "$v" > "$work/after-loss.json"
python3 - "$work/after-loss.json" <<'PY'
import json, sys
s = json.load(open(sys.argv[1]))
a = s["archive"]["body"]
assert a["dispatched_bytes"] > 0
assert a["spendable_bytes"] == 2_000_000 - a["dispatched_bytes"]
assert s["locally_acknowledged_bytes"] == s["clearing"]["body"]["accrued_picodollars"] == 0
PY
"$k" play --max-picodollars 20000000 --count 2 "$cut" "$pass" "$book" "$a" "$wallet" \
  -- "$t" serve "$v" > "$work/first.webm"
"$k" reconcile "$pass" "$book" "$a" "$wallet" -- "$t" serve "$v" > "$work/primary-fee.json"
```

The second archive starts with zero capacity for this publisher. Its operator grants storage and the publisher offers the original ciphertext from its private publication outbox. The second pass reuses the identical signed membership and binds a new spending authorization to the second archive's credential. The viewer chooses its own fallback maximum. The checkpoint selects segment two. Use `--resume` to continue the same WebM stream across archives. A fresh `--start 2` includes another WebM header and belongs in a separate file. After a partial pipe write, discard the incomplete tail before appending. Use file output for automatic repair.

```sh
mv "$v/wallets/archive.json" "$work/primary-archive-offline"
"$k" capacity "$v" mira --archive archive-b --bytes 2000000
"$k" replicate "$v" "$cut" > "$work/second-custody.json"
fallback="$work/fallback"
"$k" admit "$v" "$cut" reader --archive archive-b --bytes 1000000 \
  --picodollars-per-byte 7 "$fallback"
if "$k" play --resume --max-picodollars 6999999 "$cut" "$fallback" "$book" "$a" "$wallet" \
  -- "$t" serve "$v" > "$work/refused.webm"
then exit 1
fi
test ! -s "$work/refused.webm"
"$k" play --resume --max-picodollars 7000000 "$cut" "$fallback" "$book" "$a" "$wallet" \
  -- "$t" serve "$v" > "$work/second.webm"
cat "$work/first.webm" "$work/second.webm" > "$work/resumed.webm"
cmp "$work/source/film.webm" "$work/resumed.webm"
ffmpeg -v error -xerror -i "$work/resumed.webm" -map 0:v:0 -map 0:a:0 -f null -
"$k" reconcile "$fallback" "$book" "$a" "$wallet" -- "$t" serve "$v" > "$work/fallback-fee.json"
```

## Rotation and withdrawal

Membership names a viewer GUID. A paid order names a signing credential. After rotation in the identity registry, a fresh introduction accepts the new credential. The viewer can use it to file a historical receipt because the clearer verifies the original order and report against their original signed terms. A new admission explicitly authorizes the replacement credential to spend under a new offer. Status on the old offer retains its historical debit and shows zero spendable bytes.

The publisher can withdraw key issuance at the key service or delivery at one archive. Key withdrawal records the exact membership reference in the key service's event stream. Delivery withdrawal records the exact grant at the selected archive. Each command prints the corresponding [verified service receipt](../protocols/authorization.md#deliver-a-withdrawal). To stop both operations, deliver both withdrawals. For indexed offers use the separate [paid delegation command](media-operators.md#withdraw-a-paid-delegation). The player contacts the key service on each run by default. A viewer can explicitly retain a decryption share with `--key-cache PATH`. These are the observed outcomes for the same membership and edition.

| Withdrawal | Fresh key request | Viewer with a cached key requesting more ciphertext |
| --- | --- | --- |
| Key only | Refused | Can play within the live screening grant |
| Delivery only | Succeeds | Archive refuses dispatch |
| Both | Refused | Archive refuses dispatch |

The following checks exercise fresh introductions with both credentials, replay a historical receipt, kill the player as it starts emitting a verified segment, discard its first receipt filing before it reaches the clearer, and cut the final clearing reply before reconnecting. [Executable service specifications](../../features/applications/media.feature)

```sh
cargo test --locked --offline --test spec -- --input features/applications/media.feature
```

## Measure playback under delay

The longer fixture contains 600 seconds of moving video at 128 × 96 and 5 frames per second, plus a 48 kHz Opus audio track. It fits the implementation's 16 MiB edition limit. The playlist has 60 independently decodable ten-second segments. The relay adds 80 ms to every introduction and application round trip. Both viewers use separate wallets, signed offers and receipt journals at the same archive. The relay imposes latency only. This setup measures a local process transport with added delay.

The primary FFmpeg decoder runs at playback speed and decodes both tracks. Startup runs from launching the service fixture to the first decoded video frame. A stall is a gap whose wall time exceeds its video timestamp interval by more than 350 ms. Stall duration sums the excess over the timestamp intervals for those gaps. A second viewer starts a fresh decoder and seeks at 2, 30, 300 and 580 seconds. Seek latency includes fresh introductions, key issuance, the encrypted manifest, the selected data and decoding the first frame. The archive counts stored ciphertext bytes. Transport framing and signatures add further wire bytes.

To capture the data and check the two signed archive balances against it, run the following block in a fresh shell. The long feature can also run the screening itself when `TN_SCREENING_RUN` is unset. It lives alongside the experiment so the ordinary service suite stays quick.

```sh
set -eu
cargo build --locked --offline --release --features trust-tests/service-fixtures
trial=$(mktemp -d)
python3 experiments/media/screening.py "$trial"
TN_SCREENING_RUN="$trial" cargo test --locked --offline --test spec -- --input experiments/media/performance.feature
history=$(mktemp -d)
python3 experiments/media/history.py "$history"
```

`service-fixture play --measure` records the archive samples when its operator runs `trust-share serve --measure-archive`. The ordinary endpoint keeps its stream length private. The decision timer covers the archive lock, replay, reading and validating the retained blocks, and committing the dispatch. Introductions and network delay fall outside that timer. The history control issues nine identical one-block manifest reads early and nine late in the same archive, with 250 or more genuine delivery events between the groups. It keeps the signed offer, bytes, client, access pattern and release build fixed. [Screening driver](../../experiments/media/screening.py) · [History control](../../experiments/media/history.py) · [Long-form acceptance criteria](../../experiments/media/performance.feature)

The recorded history and paced measurements below use the MPEG-TS baseline. New trials use the WebM fixture. In the recorded history control each sample read the same 1,242-byte encrypted manifest. Median decision time across the nine early reads was 0.205 ms at 3–19 prior events. The nine late reads took a median 3.042 ms at 271–287 prior events. The archive replays the stream under the same lock that protects the allowance check and debit.

In the recorded paced run the primary viewer decoded all 3,000 frames in 599.69 seconds, with a first frame at 0.568 seconds and zero stalls above the stated threshold. Its 62 batches carried 8,849,071 ciphertext bytes for 8,827,916 bytes of MPEG-TS. The concurrent viewer's four seeks each consumed 212,483 ciphertext bytes. Time to first frame ranged from 0.486 to 0.493 seconds. Each seek fetched the encrypted manifest and the data blocks for a single segment. The long-form test checked these totals against the archive's signed balance for each viewer. [Raw decision samples and measurements](../../experiments/media/kerux-measurements.json)

A second run enabled operator telemetry. Startup was 0.576 seconds. All 3,000 frames decoded, with zero qualifying stalls. The primary viewer used 8,849,107 ciphertext bytes and the four seeks used 212,519 bytes each. Seek latency ranged from 0.488 to 0.503 seconds. Independent encryption on the two runs produced slightly different serialized manifest sizes. Both runs passed the same signed-balance checks.

The fixture uses ten-second segments. The player must receive a complete segment before emitting it, and seeks begin at segment boundaries. Shorter segments give the viewer more starting positions. A higher bitrate increases the bytes needed for each second of playback.
