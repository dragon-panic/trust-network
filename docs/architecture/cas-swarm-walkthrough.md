# Paid storage and retrieval in the CAS swarm

Three independent households retained different parts of a 32 MiB file. With the publisher offline and one household unavailable, the reader recovered the complete file. The custodian posted 44,032 delivery credits for the interrupted session and another 36 credits for audited retention. A reader then earned 1,024 credits serving its own cached ciphertext to a second viewer. These are locally issued credits on the Rust lab network. [Trial measurements](../../experiments/storage/cas-paid-swarm-measurements.json) · [Swarm architecture](paid-cas-swarm.md)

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

Choose independent signed offers directly. A JSON array of those offers lets the buyer compare partial inventories. For optional discovery see the [record Directory](../services/record-directory.md). A directory returns advertisements. The reader still verifies the current registration, provider response, price and ciphertext.

## Paid recovery with the publisher offline

Use the installed [offline launcher](../../tests/sandbox/README.md) for the [32 MiB paid recovery](../../experiments/storage/cas-paid-swarm.py) run.

```sh
"$HOME/.local/bin/tn-ipc-test" experiment experiments/storage/measure-market.py
"$HOME/.local/bin/tn-ipc-test" experiment experiments/storage/agent-market.py
"$HOME/.local/bin/tn-ipc-test" spec features/services/cas_swarm.feature features/services/block_market.feature
```

The publisher gives each household a different overlapping set of blocks. The first reader loses a provider after reading the opening and encounters an unavailable final block. The reader keeps verified progress, restores the last block, finishes the file and reads a range from cache. A second reader buys the selected range from a seed. The script checks byte identity and reconciles each household’s balances, audit and delivery earnings.

### Authority to serve a block

An authenticated buyer requests a quote by ciphertext hash. The supplier signs the block, size, offer, payout, price and deadline. A funded request commits one part of the buyer’s durable ceiling. After verifying the response the reader signs an acknowledgment. The clearer can file the evidence once and replay the same posting. A reply lost before verification leaves an uncertain reservation. Inspect it with `trust-share swarm spending SESSION`. Reconcile before approving another purchase or request a refund after expiry.

Use `trust-share swarm admit-payer NETWORK OFFER` to admit a household to the custodian and clearer. For the trusted participant CLI use `agent:NAME` or `agent:NAME:KEY` in the wallet position of `swarm agree`, `place`, `read`, `have`, `end` and refund commands. Set `TN_HOME` or `TN_AGENT_SOCKET` and configure the [agent](../applications/signing-agent.md) with a manager rule for the absolute path to `trust-share`. The trial uses `list`, `connect`, `retain` and `delivery`. Approve each priced agreement, order and acknowledgment on the agent console. The session fixes a total ceiling. Changing the ceiling requires a new session. The [agent trial](../../experiments/storage/agent-market.py) removes both participant wallet files before buying.

### What earns a retention installment

The publisher prepays up to 128 equal periods in one account transaction. Insufficient funds leave the full balance available. Each installment binds one agreement, period, observer and payout credential. Only the provider’s signed receipt over a completed inventory makes it eligible for an audit. When an acceptance has no funding record, replay creates no installment and the upload receipt omits prepayment.

The lab names one observer. Its signed random challenge selects one inventory block per period. The provider authenticates the observer and bounds the audit to one charge-free dispatch. The observer verifies the returned ciphertext address and length before signing a passing finding. One sample establishes possession of that block at the observation time. When the period closes, the clearer can file the finding and the custodian posts the installment even if the household had zero downloads. A failed or inconclusive sample holds that installment for the named arbiter. An award posts it, and a refund returns it to the publisher. Each decision and posting survives restart. An unused reservation has a one-day claim window after its period ends and can be returned with `swarm refund-expired`.

The service scenarios cover a missing sample, an offline provider, a lost posting reply, a two-period schedule, an uncertain paid download, insufficient funds and a separate reader becoming a seed. [Executable scenarios](../../features/services/cas_swarm.feature) · [Retention service](../../capabilities/swarm/src/retention.rs) · [Delivery evidence](../../capabilities/swarm/src/delivery.rs)
