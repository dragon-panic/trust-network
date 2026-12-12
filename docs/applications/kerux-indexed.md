# A signed indexed film

The indexed edition carries the publisher’s title, Kerux CAS v1 format, encrypted root, logical size and contiguous MPEG-TS segment ranges with durations. The signature schema is `kerux/vod-mpegts/2`. Hosts and prices can change without changing the edition. The [original archive commands](kerux-streaming.md) still use the first profile.

The commands below exercise local publisher preparation and a private preview. The staging directory contains the share needed to decrypt the film. Keep it private. An edition file alone identifies the cut. A public screening also needs custody, access and delivery arrangements.

## Publish, seek and resume

Run from the checkout with FFmpeg installed.

```sh
set -eu
cargo build --release --locked --offline
k="$PWD/target/release/kerux"
t="$PWD/target/release/trust-share"
work=$(mktemp -d)
sh experiments/kerux/kerux-indexed-film.sh "$work/source"
cd "$work"
"$t" init village
"$k" index village/wallets/mira.json source/film.m3u8 'Night screening' staging edition
play_indexed_film() {
    "$k" play-indexed edition staging/share.json staging/blocks session \
      village/attachment.json village/wallets/reader.json "$@"
}
play_indexed_film --start 12 --count 1 > seek.ts
cmp seek.ts source/cut-12.ts
play_indexed_film --output movie.ts --count 7
play_indexed_film --output movie.ts --resume
cat source/cut-*.ts | cmp - movie.ts
ffmpeg -v error -xerror -i movie.ts -map 0:v:0 -map 0:a:0 -f null -
mv staging/blocks offline
play_indexed_film > replay.ts
cmp replay.ts movie.ts
```

The final play reports zero fetched blocks. `session/blocks` retains verified ciphertext on disk. The player reopens the index from that cache for each segment and reuses the block shared by neighboring segments. The same [output recovery rules](kerux-hardening.md#recover-progress-during-an-outage) apply to file and pipe output. `--publisher` selects another trusted role from the attachment.

Publication scans the source to validate its framing and collect lengths and digests. Packing checks each segment against that scan and streams the concatenation into the indexed writer. Retrying the same input in the same staging directory reuses the completed private draft and restores a missing edition export. A different cut needs its own staging directory. This profile permits up to 512 segments and bounds each segment at 16 MiB. The input playlist must describe independent segments.

## What the memory experiment measures

The [release experiment](../../experiments/kerux/kerux-indexed-memory.py) repeats one 1,050,168-byte segment to hold the buffer size fixed. Both runs use a four-address preparation window, read one segment at a time and use the filesystem for the persistent block cache. The script samples Linux process high-water memory and checks the full stdout digest. The cache can occupy roughly another copy of the encrypted film on disk. The measurements exclude the filesystem page cache and decoder. The separate forty-second fixture tests actual audio and video decoding.

| Media bytes | Publish peak KiB | Playback peak KiB | Source blocks |
| ---: | ---: | ---: | ---: |
| 33,605,376 | 7,120 | 6,536 | 130 |
| 268,843,008 | 7,040 | 6,616 | 1,027 |

[Recorded digests and measurements](../../experiments/kerux/kerux-indexed-memory.json) · [Acceptance scenarios](../../features/applications/indexed_media.feature)

Run from the checkout to repeat the checks.

```sh
cargo test --locked --offline --test spec -- --input features/applications/indexed_media.feature
cargo build --release --locked --offline
python3 experiments/kerux/kerux-indexed-memory.py
```

## Buy access and play from households

The [paid media scenarios](../../features/applications/paid_media.feature) exercise the following commands on a small indexed film. [The fixture](../../tests/acceptance/media/purchase.rs) creates the village, funds Jo, obtains three signed household inventories through `trust-share swarm agree` and `place`, arranges delivery permits for Jo and announces the households to the trackers. It uses the same directory for the village and its household subdirectories as the commands below.

```sh
kerux offer village staging access --credits 100 \
  --custody alice/offer.json alice.agreement alice.receipt \
  --custody bob/offer.json bob.agreement bob.receipt \
  --custody carol/offer.json carol.agreement carol.receipt
kerux buy village village/wallets/jo.json access member --max-credits 100
kerux screen village village/wallets/jo.json member indexed alice/offer.json session \
  --cap 1024 --count 1 --output paid.ts
kerux screen village village/wallets/jo.json member indexed alice/offer.json session \
  --cap 1024 --resume --output paid.ts
kerux bill village village/wallets/jo.json member
```

The publisher checks the inventory by walking the authenticated index. The household agreements must cover every index page three times and each payload block at least twice. The earliest custody expiry sets the membership deadline. The publisher deposits the private share with the collection service and signs the offer. Offer publication and membership activation use the lab service interfaces.

The buyer accepts the exact offer under a ceiling. If posting succeeds but activation cannot reach the collection service, repeat the same purchase command. Its reservation refers to the same viewer identity and signed offer. The collection service can activate the purchase from the original posting while the publisher remains offline.

The second ceiling applies to delivery. In the four-second fixture, four 256 KiB blocks cost 1,024 credits at one credit per stored KiB. The custodian retains the ceiling for the viewer identity and signed edition across sessions. Use the original session to reuse cached blocks and output progress. A different session has no local cache and draws against the same remaining limit. A hold counts toward reserved credits. A confirmed refund restores capacity once. The signed delivery statement reports cumulative refunds separately from current usage.

For this version, cached playback through `screen` still contacts the key service and custodian. A member can explicitly keep a private share with `kerux member-share village village/wallets/jo.json member private` and play from a populated local cache with `play-indexed`. The shared lab still provides identity lookup, clearing and payment. The later independent-operator trial will exercise those boundaries.

### When a block goes missing

`kerux screen-status session` reads the local checkpoints and spending journal offline. Each attempt has its own request reference, payee, fee and state. A verified block can still be awaiting a posting or acknowledgment. A missing payload stops output at a complete segment and the error names the address. Restore a copy or arrange another household's permission, then resume the same session. While running, the player queries trackers again if a provider disappears or no one quotes a required block.

Use these operations separately. The first retries saved filings without a key, new reservation or delivery. The second authorizes an additional purchase for one uncertain dispatch. Replace the shell variable with the 64-digit request reference from the local report.

```sh
kerux reconcile-screen village village/wallets/jo.json session
kerux screen village village/wallets/jo.json member indexed alice/offer.json session \
  --cap 1024 --resume --output paid.ts --replace-order "$request"
```

The first reservation still consumes capacity. With a 1,024-credit limit, adding a 256-credit replacement to a film that needs all four blocks will leave the viewer short by 256 credits until the custodian returns the first reservation. The recovery scenario starts with a 1,280-credit limit. It finishes with 1,024 posted, 256 reserved and zero unused. Once the claim window has closed, `trust-share swarm refund-delivery village village/wallets/jo.json session "$address" --request "$request"` asks the custodian to release that specific unacknowledged reservation. Repeating it cannot release the money twice.

`kerux bill` reports the signed membership posting, delivery totals and an itemized statement tied to those totals. Check the latter against the local journal. A lost reply can leave a verified local order that the custodian has already posted. A local allocation alone cannot establish whether a reservation succeeded.

### Household terms and opt-in seeding

`trust-share swarm exposure alice --bytes 262144` allows Alice to have one large block awaiting acknowledgment per viewer. Omit the byte option to inspect the configured limit, total dispatches and outstanding bytes. Zero pauses new deliveries. The household checks the limit when quoting and again under its journal lock when dispatching. The viewer stores verified ciphertext and signed evidence before returning the acknowledgment. A later reconciliation can repeat the acknowledgment even if clearing already succeeded.

In the [second-member scenario](../../features/applications/paid_media.feature), Jo explicitly selects two ciphertext addresses from his cache, the index and first payload. His public credential is in `payout`, the two addresses are in `cached` one per line, and `root` names the signed edition’s index address. The lab operator enrolls the seed endpoint, and Jo grants the second member a permit. The seed advertises to its own tracker for this example.

```sh
trust-share swarm init seed --capacity 524288 --period-seconds 600 \
  --installment 0 --credits-per-kib 2 --payout payout
trust-share swarm enroll village seed/offer.json seed/offer.json jo reader
trust-share swarm exposure seed --bytes 262144
trust-share swarm agree seed/offer.json village/wallets/jo.json "$root" session/blocks cached seed.agreement
trust-share swarm place village seed/offer.json village/wallets/jo.json seed.agreement session/blocks seed.receipt
trust-share swarm announce village seed seed/offer.json "$root"
trust-share swarm permit village seed seed.agreement reader
kerux buy village village/wallets/reader.json access second --max-credits 100
kerux screen village village/wallets/reader.json second indexed seed/offer.json second-session \
  --cap 1024 --count 1 --output second.ts
```

The second viewer pays 512 credits per block. Jo receives both postings in the earnings section of his bill. They increase his account balance and leave the delivery allowance on his own screening unchanged.
