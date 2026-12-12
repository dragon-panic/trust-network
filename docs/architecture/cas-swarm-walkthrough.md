# Paid storage and retrieval in the CAS swarm

Three independent households retained different parts of a 32 MiB file. With the publisher offline and one household unavailable, the reader recovered the complete file. The custodian posted 43,776 delivery credits to the three households and another 36 credits for audited retention. A reader then earned 1,024 credits serving its own cached ciphertext to a second viewer. These are locally issued credits on the Rust lab network. [Trial measurements](../../experiments/storage/cas-paid-swarm-measurements.json) · [Swarm implementation plan](paid-cas-swarm.md)

## A verified indexed read

Run from the checkout with a fresh working directory. The private share file contains the root and its decryption key. Give a storage provider only the ciphertext and its chosen inventory. The [file-sharing ticket](../../applications/trust-share) uses a separate encrypted manifest. Use `cas pack` for the indexed share below.

```sh
set -eu
cargo build --release --locked --offline
t="$PWD/target/release/trust-share"
w=$(mktemp -d)
dd if=/dev/zero of="$w/source" bs=1048576 count=32 status=none
"$t" cas pack "$w/source" "$w/blocks" "$w/share"
"$t" cas read "$w/blocks" "$w/share" > "$w/copy"
cmp "$w/source" "$w/copy"
"$t" cas read "$w/blocks" "$w/share" --start 262096 --length 8 > "$w/range"
test "$(wc -c < "$w/range")" -eq 8
```

The writer spools ordered 32-byte addresses in an unlinked temporary file and seals the index backwards. The reader verifies the selected blocks against their ciphertext addresses, opens them under the share key and emits the requested interval. A range near the end of a linked index traverses the preceding index pages. It skips the corresponding data blocks. The application tests include an address split across a page boundary and a composite built while both child payloads are offline.

| Source | Encrypted data blocks | Index spool bytes | Sampled pack peak KiB | Sampled read peak KiB |
| --- | ---: | ---: | ---: | ---: |
| 32 MiB | 129 | 4,144 | 5,408 | 5,516 |
| 256 MiB | 1,025 | 32,816 | 5,268 | 5,480 |

Each large-mode run needed one encrypted index block. Both decoded SHA-256 digests matched their source. The benchmark samples the Linux process high-water mark after exec and drains the reader through a pipe. The multipage test selects small mode to exercise continuation pages on a much smaller input. [Reproduction script](../../experiments/storage/cas-index.py) · [Indexed object and custody specifications](../../features/services/cas_swarm.feature)

## Three independent households

The following command runs the three-node walkthrough through the release CLI. It leaves each participant's wallet, signed offer, private block directory and event journals in its own subdirectory for inspection. The processes share the lab network's identity and circuit-admission services. Application custody and tracker journals belong to individual participants.

```sh
set -eu
cargo build --release --locked --offline
trial=$(mktemp -d)
python3 experiments/storage/cas-discovery.py "$trial"
cargo test --locked --offline --test spec -- --input features/services/cas_swarm.feature
```

1. Each household creates its own wallet and publishes a signed offer with `trust-share swarm init`. The network operator uses `swarm enroll` to recognize the service and allow selected callers to establish a circuit. A node can join after the network starts.
2. The publisher uses `swarm agree` to sign for an exact subset and term. `swarm place` reserves the full installment schedule with the custodian, obtains capacity for its distinct blocks, sends verified blocks through the participant's endpoint and requests its signed inventory receipt. A retry reuses the agreement. A provider with an incomplete inventory withholds its receipt and visibility through `Have`. Overlapping agreements on one disk share physical bytes. Reclamation under the custody lock respects all live reservations.
3. Bob joins Alice and Carol joins Bob using `swarm join`. A reader starts with one bootstrap offer. Each responding peer supplies nearby signed profiles, the reader verifies their identity bindings, and it follows bounded XOR-distance referrals. Announcements are copied to as many as three reachable neighbors closest to the lookup key. Signed lease revisions and withdrawals survive process restarts. A recovered peer can synchronize through `swarm sync`.
4. `swarm announce` publishes a root lease. `swarm announce-blocks` groups up to 64 opted-in individual block records by destination peer. `swarm locate --measure` follows referrals, asks the candidates for fresh presence, and returns verified provider profiles with lookup and query counts. Presence can change before a subsequent transfer.

An isolated tracker can temporarily be missing a withdrawal that reached other peers. Lookup chooses the highest signed revision it observes, and the provider checks current local holdings when answering presence. The outage scenario reconnects a peer, synchronizes the withdrawal, submits the earlier signed revision again, and observes its rejection. A separate short lease expires on the real clock. [Discovery experiment](../../experiments/storage/cas-discovery.py)

The three-household release contained nine distinct blocks. The encrypted root had three copies and the other eight blocks each had one. Both discovery paths identified the correct providers for every block.

| Discovery path | Signed advertisements | Registration requests | Acknowledged lease copies | Lookup hops | Direct presence queries |
| --- | ---: | ---: | ---: | ---: | ---: |
| One lease per release and provider | 3 | 9 | 9 | 27 | 27 |
| Batched leases for individual ciphertext blocks | 11 | 9 | 33 | 27 | 11 |

Batching kept the network registration count equal in this topology. The trackers still carried 33 signed lease copies for individual blocks. Root leases suit a participant retaining a known release inventory. The block path lets a cache with one useful block advertise it directly and spared this reader 16 presence queries across the nine lookups. This run used three reachable trackers and a separate lookup per block. [Discovery measurements](../../experiments/storage/cas-discovery-measurements.json) · [Memory and index measurements](../../experiments/storage/cas-index-measurements.json)

## Paid recovery with the publisher offline

Run the experiment from the repository root. It creates independent participant wallets, journals, ciphertext stores and reader sessions in the supplied empty directory. The script removes the publisher wallet and staging blocks from their normal locations before either reader starts. The independent single-provider comparison has its own tracker and grants.

```sh
cargo build --release --locked --offline
trial=$(mktemp -d)
python3 experiments/storage/cas-paid-swarm.py "$trial" --period-seconds 50
cargo test --locked --offline --test spec -- --input experiments/storage/cas-paid-swarm.feature
```

Alice, Bob and Carol each accepted 87 of the 130 stored blocks. The encrypted index had three copies and each data block had two. Alice and Bob charged one credit per stored KiB and Carol charged two. Each household quoted 12 credits per audited period. In the comparison, one provider held all 130 blocks and charged one credit per stored KiB.

| Recorded measure | Single provider | Partial providers with interruption and recovery |
| --- | ---: | ---: |
| Logical file | 32 MiB | 32 MiB |
| Ciphertext delivered | 34,078,720 bytes | 34,078,720 bytes |
| Block deliveries | 130 | 129 before interruption, 1 on resume |
| Peak simultaneous Get requests | 4 at one provider | 4 requests, up to 2 providers active |
| Tracker hops | 1 | 3 initially, 2 on resume |
| Batched inventory and price queries | 34 | 105, including 32 failed queries |
| Delivery fee | 33,280 credits | 43,776 credits |
| Measured elapsed time | 1.003 s | 1.402 s plus 0.143 s to resume |
| Logical throughput | 31.90 MiB/s | 20.71 MiB/s including the replay of cached bytes |

Carol’s tracker went offline before the read and returned. Bob’s provider went offline after at least 1 MiB of plaintext had been written. The remaining hosts covered the file until the experiment deliberately withheld the final data block everywhere in the partial swarm. The reader reported its exact ciphertext address and left a verified 33,548,672-byte prefix. Restoring that block and reopening the same session produced the matching full-file SHA-256 with zero duplicate deliveries. A cross-block eight-byte range then needed zero network requests. These timings use release-mode subprocesses and pipes on one machine. The price difference reflects the selected households’ rates and the surviving inventory. [Experiment](../../experiments/storage/cas-paid-swarm.py) · [Recorded output](../../experiments/storage/cas-paid-swarm-measurements.json)

| Provider | Delivery credits | Retention credits | Closing balance |
| --- | ---: | ---: | ---: |
| Alice | 22,272 | 12 | 22,284 |
| Bob | 512 | 12 | 524 |
| Carol | 20,992 | 12 | 21,004 |
| Single comparison provider | 33,792 | 0 | 33,792 |
| Reader-operated seed | 1,024 | 0 | 1,024 |

The comparison provider’s total includes 512 credits for a separate two-block probe that identified the final data address. The first reader kept the encrypted index and final data block, placed them at its own provider, set its rate and granted Jo delivery. Jo used them to open the last byte of the file. The script reconciles individual signed posting amounts to each provider balance, checks that the publisher paid 36 credits and checks both viewers’ available and reserved balances. Random encryption and wallet generation change block addresses and which household wins an equally priced order on a later run.

### Authority to serve a block

An operator enrolls the viewer for a circuit and issues a delivery grant for a particular inventory with `swarm permit`. The grant binds the provider offer, custody agreement, release root, viewer credential and expiry. A reader presents a signed order for the exact block and a custodian-signed reservation. The provider checks the grant against its own live custody journal at dispatch. It sends ciphertext under that order at most once. Only the private share holder needs the file key.

A household can spend earned credits using the wallet that owns its payout account. The network operator can use `swarm admit-payer NETWORK OFFER` to admit that participant to the custodian, and a serving household can name the participant’s offer in `swarm permit`. A role name works for the built-in viewers. For example, `swarm admit-payer NETWORK reader` grants the reader a payment circuit. The seed scenario earns eight credits under an independent wallet and spends four of them on another household’s index.

The CLI reads the encrypted index in order and schedules up to four data blocks at a time. An authenticated quote identifies an available block under the viewer’s grant. The viewer allocates the quoted amount under a single spending-session lock before requesting delivery. The clearer matches the provider’s signed dispatch to the viewer’s signed acknowledgment of the same verified ciphertext. The custodian posts the exact integer amount to the payout credential named in the offer. The viewer can opt into per-block DHT queries with `--isolated-fallback` when root advertisements yield no eligible host.

These commands use the trial directory from the example above. The read reuses the existing paid session and its original fee ceiling. It works from the verified cache after the custody term ends.

```sh
t="$PWD/target/release/trust-share"
(
  cd "$trial"
  "$t" swarm read network network/wallets/reader.json alice/offer.json share reader-session \
    --cap 80000 --start 262096 --length 8 > cached-range
  cmp cached-range range
  "$t" swarm spending reader-session
  "$t" swarm balance network carol/offer.json
)
```

If a reply is lost after dispatch and before verification, that reservation remains outstanding. Reopening the session reports the uncertain address without issuing another Get. The viewer can separately authorize another session and fee ceiling, or recover the unused reservation after its claim window with `swarm refund-delivery`. A failure after verified evidence was saved can replay the same posting. Each spending statement reports the allocation, unused ceiling, state and signed posting for each order.

### What earns a retention installment

The publisher prepays up to 128 equal periods in one account transaction. Insufficient funds leave the full balance available. Each installment binds one agreement, period, observer and payout credential. Only the provider’s signed receipt over a completed inventory makes it eligible for an audit. When an acceptance has no funding record, replay creates no installment and the upload receipt omits prepayment.

The lab names one observer. Its signed random challenge selects one inventory block per period. The provider authenticates the observer and bounds the audit to one charge-free dispatch. The observer verifies the returned ciphertext address and length before signing a passing finding. One sample establishes possession of that block at the observation time. When the period closes, the clearer can file the finding and the custodian posts the installment even if the household had zero downloads. A failed or inconclusive sample holds that installment for the named arbiter. An award posts it, and a refund returns it to the publisher. Each decision and posting survives restart. An unused reservation has a one-day claim window after its period ends and can be returned with `swarm refund-expired`.

The service scenarios cover a missing sample, an offline provider, a lost posting reply, a two-period schedule, an uncertain paid download, insufficient funds and a separate reader becoming a seed. [Executable scenarios](../../features/services/cas_swarm.feature) · [Retention service](../../capabilities/swarm/src/retention.rs) · [Delivery evidence](../../capabilities/swarm/src/delivery.rs)
