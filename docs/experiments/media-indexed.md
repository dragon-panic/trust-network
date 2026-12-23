# A signed indexed film

This exercise uses the [test service fixture](../../tests/fixtures) and disposable homes. To publish your own recording, use [Publisher](../applications/tn-app.md#publish-a-post-and-a-recording-together).

The indexed edition carries the publisher’s title, CasV1 format, encrypted root, logical size and contiguous [WebM cut ranges](media-streaming.md#webm-cut-format) with durations. The signature schema is `media/indexed-webm-av1-opus/1`. Hosts and prices can change without changing the edition. The [archive commands](media-streaming.md) use a separate format limited to 16 MiB per edition.

The commands below exercise local publisher preparation and a private preview. The staging directory contains the share needed to decrypt the film. Keep it private. An edition file alone identifies the cut. A public screening also needs custody, access and delivery arrangements.

The [desktop](../applications/tn-app.md#play-a-selection-in-the-desktop) can open saved recordings. The separate [cache-only test](../../tests/fixtures/tn-source.rs) exercises a paid indexed membership with all providers offline.

## Publish, seek and resume

Run from the repository root after [setup](../../GETTING_STARTED.md#build-on-linux). The subshell keeps the working directory unchanged for the next example.

```sh
set -eu
cargo build --release --locked --offline --features trust-tests/service-fixtures
k="$PWD/target/release/service-fixture"
t="$PWD/target/release/trust-share"
work=$(mktemp -d)
sh tests/media/indexed.sh "$work/source"
(
  cd "$work"
  "$t" init village
  "$k" index village/wallets/mira.json source/film.m3u8 'Night screening' staging edition
  play_indexed_film() {
      "$k" play-indexed edition staging/share.json staging/blocks session \
        village/attachment.json village/wallets/reader.json "$@"
  }
  play_indexed_film --start 12 --count 1 > seek.webm
  cmp seek.webm source/cut-12.webm
  play_indexed_film --output movie.webm --count 7
  play_indexed_film --output movie.webm --resume
  cmp source/film.webm movie.webm
  ffmpeg -v error -xerror -i movie.webm -map 0:v:0 -map 0:a:0 -f null -
  mv staging/blocks offline
  play_indexed_film > replay.webm
  cmp replay.webm movie.webm
)
```

The final play reports zero fetched blocks. `session/blocks` retains verified ciphertext on disk. The player reopens the index from that cache for each segment and reuses the block shared by neighboring segments. The same [output recovery rules](media-hardening.md#recover-progress-during-an-outage) apply to file and pipe output. `--publisher` selects another trusted role from the attachment.

Publication scans the source to validate its framing and collect lengths and digests. Packing checks each segment against that scan and streams all complete cuts into the indexed writer. The logical size includes repeated WebM headers. The player emits a single header across a continuous output, including file resumes. Retrying the same input in the same staging directory reuses the completed private draft and restores a missing edition export. A different cut needs its own staging directory. This profile permits up to 512 segments and bounds each segment at 16 MiB. The input playlist must describe independent segments.

## What the memory experiment measures

The [release experiment](../../experiments/media/indexed-memory.py) repeats one segment to hold the buffer size fixed. In this run each WebM cut occupies 1,003,128 bytes, including a 772-byte header. The stored total counts every header. Output includes only the first one. Both runs use a four-address preparation window, read one segment at a time and use the filesystem for the persistent block cache. The script samples Linux process high-water memory and checks the full stdout digest. The cache can occupy roughly another copy of the encrypted film on disk. The measurements exclude the filesystem page cache and decoder. The separate forty-second fixture tests actual audio and video decoding.

| Stored bytes | Emitted bytes | Publish peak KiB | Playback peak KiB | Source blocks |
| ---: | ---: | ---: | ---: | ---: |
| 32,100,096 | 32,076,164 | 8,264 | 7,744 | 124 |
| 256,800,768 | 256,603,908 | 8,396 | 7,820 | 981 |

[Recorded digests and measurements](../../experiments/media/kerux-indexed-memory.json) · [Acceptance scenarios](../../features/applications/indexed_media.feature)

Run from the checkout to repeat the checks.

```sh
cargo test --locked --offline --test spec -- --input features/applications/indexed_media.feature
cargo build --release --locked --offline --features trust-tests/service-fixtures
python3 experiments/media/indexed-memory.py
```

## Buy access and play from households

Run the [paid media scenarios](../../features/applications/paid_media.feature) from the repository root for a complete example.

```sh
cargo test --locked --offline --test spec -- --input features/applications/paid_media.feature
```

For a hands-on run, start in the repository root after [setup](../../GETTING_STARTED.md#build-on-linux). Use one shell for the following blocks. The [four-second fixture](../../tests/acceptance/media/purchase.rs) fits in three data blocks and an index. Each household below stores the index and skips a different data block. Keep the working directory private. It contains wallets, keys and the publisher’s draft.

The last argument to `swarm issue` identifies the [credit instruction](../../services/payment/README.md#retry-an-instruction). Repeat the same command to retry. Choose a fresh UUID to credit the account again.

```sh
set -eu
cargo build --release --locked --offline --features trust-tests/service-fixtures
repo=$PWD
export PATH="$repo/target/release:$PATH"
work=$(mktemp -d)
sh tests/media/short.sh "$work/source"
cd "$work"
trust-share init village
trust-share swarm issue village jo 10000 445a3d7d-c03c-4b3b-8981-2201a66051e5
service-fixture index village/wallets/mira.json source/film.m3u8 'Night screening' staging indexed
python3 - <<'PYTHON'
import json
from pathlib import Path

draft = json.loads(Path("staging/draft.json").read_text())
for i, host in enumerate(["alice", "bob", "carol"]):
    blocks = [b for n, b in enumerate(draft["data"]) if n % 3 != i]
    addresses = [bytes(b).hex() for b in blocks + draft["index"]]
    Path(host + ".inventory").write_text("\n".join(addresses))
PYTHON
```

Mira funds the storage agreements. Jo chooses a list of signed offers and asks each supplier for quotes by hash. Complete the screening within the 600-second custody term.

```sh
for host in alice bob carol
do
  offer="$host/offer.json"
  trust-share swarm init "$host" --capacity 1048576 --period-seconds 600 \
    --installment 12 --credits-per-kib 1
  trust-share swarm enroll village "$offer" mira jo
  trust-share swarm agree "$offer" village/wallets/mira.json \
    staging/blocks "$host.inventory" "$host.agreement"
  trust-share swarm place village "$offer" village/wallets/mira.json \
    "$host.agreement" staging/blocks "$host.receipt"
done
python3 - <<'PYTHON'
from pathlib import Path
import json
offers = [json.loads(Path(name, "offer.json").read_text()) for name in ("alice", "bob", "carol")]
Path("suppliers").write_text(json.dumps(offers))
PYTHON
```

The publisher sets the membership price. Jo buys access, plays one segment and resumes the same output. Before resuming, save the two addresses in Jo’s cache for the optional seeding example. Check that the completed film matches the source.

```sh
service-fixture offer village staging access --credits 100 \
  --custody alice/offer.json alice.agreement alice.receipt \
  --custody bob/offer.json bob.agreement bob.receipt \
  --custody carol/offer.json carol.agreement carol.receipt
service-fixture buy village village/wallets/jo.json access member --max-credits 100
service-fixture screen village village/wallets/jo.json member indexed suppliers session \
  --cap 1024 --count 1 --output paid.webm
(cd session/blocks && printf '%s\n' *) > cached
service-fixture screen village village/wallets/jo.json member indexed suppliers session \
  --cap 1024 --resume --output paid.webm
cmp source/film.webm paid.webm
service-fixture bill village village/wallets/jo.json member > bill.json
```

In `bill.json`, expect `membership.body.paid` to be 100, `delivery.body.posted` to be 1,024 and `delivery.body.reserved` to be zero.

The publisher checks the inventory by walking the authenticated index. The household agreements must cover every index page three times and each payload block at least twice. The inclusive membership deadline is one second before the earliest exclusive custody end. The publisher signs the offer and deposits it with the private share at the collection service.

The buyer accepts the exact offer under a ceiling. If posting succeeds but activation cannot reach the collection service, repeat the same purchase command. Its reservation refers to the same viewer identity and signed offer. The collection service can activate the purchase from the original posting while the publisher remains offline.

The second ceiling applies to delivery. In the four-second fixture, four 256 KiB blocks cost 1,024 credits at one credit per stored KiB. The custodian retains the ceiling for the viewer identity and signed edition across sessions. Use the original session to reuse cached blocks and output progress. A different session has no local cache and draws against the same remaining limit. A hold counts toward reserved credits. A confirmed refund restores capacity once. The signed delivery statement reports cumulative refunds separately from current usage.

Even with cached blocks, `screen` contacts the key service and custodian. To play offline, save a private share with `service-fixture member-share village village/wallets/jo.json member private` while the key service is available, then use `play-indexed` with the populated cache. The [operator walkthrough](media-operators.md) shows how lookup, clearing and payment work across separate installations.

### When a block goes missing

`service-fixture screen-status session` reads the local checkpoints and spending journal offline. Each attempt has its own request reference, payee, fee and state. A verified block can still be awaiting a posting or acknowledgment. A missing payload stops output at a complete segment and the error names the address. Restore a copy or add another signed offer to the supplier list, then resume the same session.

Skip this block after a successful play. For a session with an uncertain dispatch, use these operations separately. The first retries saved filings without a key, new reservation or delivery. The second authorizes an additional purchase for one uncertain dispatch. Replace the shell variable with the 64-character hexadecimal request reference from the local report.

```sh
service-fixture reconcile-screen village village/wallets/jo.json session
service-fixture screen village village/wallets/jo.json member indexed suppliers session \
  --cap 1024 --resume --output paid.webm --replace-order "$request"
```

The first reservation still consumes capacity. With a 1,024-credit limit, adding a 256-credit replacement to a film that needs all four blocks will leave the viewer short by 256 credits until the custodian returns the first reservation. The recovery scenario starts with a 1,280-credit limit. It finishes with 1,024 posted, 256 reserved and zero unused. Once the claim window has closed, `trust-share swarm refund-delivery village village/wallets/jo.json session "$address" --request "$request"` asks the custodian to release that specific unacknowledged reservation. Repeating it cannot release the money twice.

`service-fixture bill` reports the signed membership posting, delivery totals and an itemized statement tied to those totals. Check the latter against the local journal. A lost reply can leave a verified local order that the custodian has already posted. A local allocation alone cannot establish whether a reservation succeeded.

### Household terms and opt-in seeding

`trust-share swarm exposure alice --bytes 262144` allows Alice to have one large block awaiting acknowledgment per viewer. Omit the byte option to inspect the configured limit, total dispatches and outstanding bytes. Zero pauses new deliveries. The household checks the limit when quoting and again under its journal lock when dispatching. The viewer stores verified ciphertext and signed evidence before returning the acknowledgment. A later reconciliation can repeat the acknowledgment even if clearing already succeeded.

In the [second-member scenario](../../features/applications/paid_media.feature), Jo explicitly selects two ciphertext addresses from his cache, the index and first payload. Continue in the same working directory. The first play saved both addresses in `cached`. Extract Jo’s public payout credential from the attachment. The lab operator admits the reader to the seed endpoint. The reader uses its offer directly.

```sh
python3 - <<'PYTHON'
import json
from pathlib import Path

roles = json.loads(Path("village/attachment.json").read_text())["roles"]
Path("payout").write_text(json.dumps(roles["jo"]))
PYTHON
trust-share swarm issue village reader 2000 f4299a8e-7e1e-48e3-8cd4-ac87c07b7fde
trust-share swarm init seed --capacity 524288 --period-seconds 600 \
  --installment 0 --credits-per-kib 2 --payout payout
trust-share swarm enroll village seed/offer.json seed/offer.json jo reader
trust-share swarm exposure seed --bytes 262144
trust-share swarm agree seed/offer.json village/wallets/jo.json session/blocks cached seed.agreement
trust-share swarm place village seed/offer.json village/wallets/jo.json seed.agreement session/blocks seed.receipt
service-fixture buy village village/wallets/reader.json access second --max-credits 100
service-fixture screen village village/wallets/reader.json second indexed seed/offer.json second-session \
  --cap 1024 --count 1 --output second.webm
cmp second.webm source/cut-00.webm
service-fixture bill village village/wallets/jo.json member > after-seeding.json
python3 - <<'PYTHON'
import json
from pathlib import Path

before = json.loads(Path("bill.json").read_text())
after = json.loads(Path("after-seeding.json").read_text())
assert before["delivery"]["body"] == after["delivery"]["body"]
print([posting["body"]["paid"] for posting in after["lines"]["body"]["earnings"]])
PYTHON
cd "$repo"
```

Expect `[512, 512]`. The second viewer pays 512 credits per block. Jo receives both postings in the earnings section of his bill. They increase his account balance and leave the delivery allowance on his own screening unchanged.

## Use an authorized network source

The [network source](../../capabilities/media-delivery/src/indexed/network.rs) is a Rust entry point for a trusted screening operator. Supply the network role pins, viewer credential, membership pass and Archive credential in `indexed::network::Access`. Pass an exchange on the operator's admitted Archive channel to `Screening::play_network`. The operator controls which path and budget can carry the exchange. Keep wallets, routes and purchasing authority outside the decoder. The [cache-only example](../../tests/fixtures/tn-source.rs) never falls back to the network.

The player verifies the membership and publisher, checks the exact edition and reader share and validates the segment map. It checks expiry on block access. A local hit still has to match its hash. On a miss, request a signed stock quote for that hash from the pinned Archive. Only zero-price Archive terms are accepted. The operator may separately pay for [carriage](../services/transit.md#account-for-a-class).

Keep the private session directory and original output file together. Each missing block has a saved order ID and quote under the viewer and provider. Interrupting an order leaves its outcome unknown. Open a fresh circuit to the same provider and retry with the saved order. The Archive client verifies the signed dispatch, part offsets, complete length and hash. An expired unresolved quote stops that attempt. A different provider requires a separate explicit selection.

Set `Selection::resume` for the same output. The WebM reader checks the file identity and prefix digest, reuses verified ciphertext and continues at the first unfinished segment. The [workshop trial](../experiments/virtual-links.md#change-carriers-during-playback) restarts the viewer between dispatch parts and checks both the completed file and decoded video and audio.
