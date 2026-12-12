# Trust Network

Mira publishes a file for a named reader. The archive keeps encrypted blocks, a function provider inspects the pinned edition, and the reader signs what arrived. The clearinghouse can then calculate a fee. Only the custodian holding Mira's reservation can post it. Each decision leaves a record its issuer can stand behind.

The [milestones and service coverage](MILESTONES.md) connect the implementation to the [Trust Internet design](docs/README.md).

## Start with the workspace

The root Rust package is the [`trust-network` SDK](src/lib.rs). An [independent client](tests/architecture/consumer) uses it to call the calculator with a public attachment and its own wallet. Use the [workspace guide](docs/architecture/workspace.md) for dependency rules and the [migration inventory](docs/architecture/migration.md) to find a former module.

| To work on | Start here |
| --- | --- |
| Identity, signatures and client calls | [Foundations](crates) |
| Provider decisions and journals | [Services](services) |
| Content, custody and paid delivery | [Capabilities](capabilities) |
| Applications | [Kerux](applications/kerux) · [File sharing](applications/trust-share) · [Calculator](applications/calculator) |
| Setup and command-line entry points | [Lab](tools/trust-lab) · [CLI](tools/trust-cli) · [Benchmarks](tools/trust-bench) |
| Verification | [Tests](tests) · [Experiments](experiments) · [Architecture checks](tests/architecture) |

## Run a transfer

Build on Linux with Rust 1.89 or later, Cargo and the libsodium development library. The cross-implementation test suite also uses Python 3.8 or later with its standard SQLite module. The store uses a local filesystem with file locks and hard links. On Debian and Ubuntu the native package is `libsodium-dev`. If your Cargo registry is populated, the commands also accept `--offline`.

```sh
cargo test --locked
cargo build --locked
bin=target/debug/trust-share
work=$(mktemp -d)

"$bin" init "$work/village"
dd if=/dev/urandom of="$work/cut.bin" bs=1024 count=45 status=none
"$bin" share "$work/village" "$work/cut.bin" "$work/ticket.json" --to reader
"$bin" status "$work/village"

"$bin" fetch "$work/village" "$work/ticket.json" "$work/copy.bin" \
  --as reader --receipt "$work/receipt.json"
cmp "$work/cut.bin" "$work/copy.bin"
"$bin" status "$work/village"
"$bin" verify "$work/village/attachment.json" "$work/receipt.json"
```

After publication, the custodian has reserved 120 cooperative credits. The runner’s balance is still zero. After pickup, 45 eligible KiB at two credits each pay the runner 90 credits and release 30. Repeating the fetch returns the original posting. Trying the same ticket with `--as observer` exercises the denied-pickup path. The operator's `status` query replays the production and runner accounts, job count, and archive traffic.

To sample a retained block, run `"$bin" audit "$work/village" "$work/ticket.json"`. Mira signs the sample address, observed digest, byte count and deadline outcome. The host debits a separate audit allowance of 65,576 ciphertext bytes for that inventory. This operation leaves the runner’s fee alone.

The full lab provisions named wallets for the participants and providers on one machine. `fetch` selects a lab wallet and starts the provider as a separate process. For an independent client, take the reader's own wallet, the private ticket, and an independently trusted copy of the public attachment. `receive` takes a command that carries the provider's standard input and output. For example, a host with the binary and village installed can expose the same service through SSH.

```sh
trust-share receive attachment.json reader-wallet.json ticket.json copy.bin \
  --receipt receipt.json -- ssh village.example trust-share serve /srv/village
```

The client verifies and decrypts the file on its own side of the connection. The archive gets block addresses. The authorized inspection worker also receives the share so it can do its job. The receipt bundle contains identifiers, terms, usage, a plaintext digest and signed observations. Its verification needs the public attachment and the bundle alone. Keep the ticket private because it includes the file decryption key.

## Domain boundaries, CQRS and event sourcing

Each bounded context owns a decision. Command handlers read their aggregate history and emit domain events. Query handlers can project the same history into a different shape, such as one participant’s balance or the archive’s audit traffic. [ADR 0002](docs/decisions/0002-ddd-cqrs-event-sourcing.md) follows one inspection fee from earned to paid and explains how a lost reply can be retried safely.

| Bounded context | Decision it owns | Query or evidence |
| --- | --- | --- |
| Directory, identity data and circuits | Recognize an IDS in one network, associate a credential with a GUID, authorize an actor-service pair | Scoped locator, signed descriptor, active session |
| Archive and publication | Commit to a ciphertext inventory, spend a delivery allowance, advance an edition at an expected revision | Signed retention receipt, traffic by purpose, current edition and subscription cursor |
| Function orders | Accept exact terms within a delegate's scope and budget, bind one saved reference to one job, record the result | Signed grant cutoff, order acceptance and inspection for the booked edition |
| Clearinghouse and payment custodian | Determine what was earned from matching evidence, then independently decide whether the instruction can draw on reserved funds | Signed calculation, posting and released surplus |

The source of truth lives under `village/providers/<provider-guid>/`. A command locks its provider stream, replays committed events, checks the local invariant, then atomically installs its next numbered JSON event. A retry can return a previous receipt without appending. Queries fold committed events into read models. Ciphertext blocks live alongside the archive stream. Active session keys stay in memory. [Event store](crates/trust-store/src/lib.rs) · [Recovery scenarios](features/network/event_history.feature)

A publication saves its order reference and prepared upload before committing to providers. Repeat the same `share` with the same source, recipient and ticket path to resume. Each provider owns its own commit. The client writes the destination after verifying the blocks and the inspection result, then acknowledges pickup. Existing files with different contents produce a conflict.

## Experiments

```sh
"$bin" init "$work/small" --calculator-only
"$bin" calc "$work/small" 19 23
cargo test --test spec -- --name 'Friday editor'
cargo test --test spec -- --name 'leave the first host'
cargo test --test spec -- --name 'last available credits'
```

The calculator-only network works before anyone provisions an archive or issues credits. The production scenario follows one fixed-fee order through staff turnover and a recut. The exit scenario takes the original archive offline. The credit race makes two callers compete for the same remaining balance. Unbound Gherkin steps fail the suite.

The lab chooses UUIDv4 identities, Ed25519 portable signatures, SHA-256 ciphertext addresses and libsodium authenticated encryption. A service signs its circuit introduction and seals a fresh session key to the actor's signed ephemeral key. The framing and claim schemas are versioned experimental choices. The signed evidence identifies who observed an event. A relying party still chooses which observers and institutions to recognize.

Files are limited to 16 MiB in 64 KiB blocks. The offer gives the publisher one day to retry and the reader seven days to collect. Each named retrieval grant covers three inventory transfers. The inspection offer charges for input KiB rounded up. Replay reads a provider's history on every command, and the archive charges separately for each dispatched block. These costs are visible places to experiment with batching, snapshots and alternate providers. The shipped tests exercise local filesystems and subprocess streams. The archive profile also runs on a separately keyed Python/SQLite host over the same circuit protocol.

## Change archive hosts

The Rust reader can keep its original ticket when the ciphertext changes hands. The new host signs its own retention agreement. Mira opens a circuit to that host and grants delivery to the reader's GUID. The normal `receive` command accepts a locally configured `--archive-route` for this pickup. The runner, clearinghouse and custodian keep their original agreements.

The experiment below generates a disposable network in an empty directory. The migration takes that fixture's original archive storage and signing wallet offline, attempts a read before Mira grants access, collects the file from the second host, and verifies its signed posting.

```sh
cargo build --release --locked
work=$(mktemp -d)
python3 interop/experiment.py setup --directory "$work"
python3 interop/experiment.py migrate --directory "$work"
cmp "$work/source" "$work/restored"
target/release/trust-share verify "$work/village/attachment.json" "$work/posting"
```

For another implementation, use the signed examples, wire contract and black-box cases. The measured experiment includes a per-host comparison of fresh and reused circuits. [Archive read profile and conformance kit](docs/protocols/archive-read-profile.md) · [Gherkin scenarios](features/services/archive_interop.feature)

## Kerux screening experiments

A fresh player can present a publisher-issued membership to recover a private share after the studio exits. The screening experiments also reconcile two signed delivery reports, attribute a catalog referral, price the same viewing month two ways and simulate a conditional film season. [Results and CLI walkthrough](docs/experiments/kerux-experiments.md) · [Executable screening specifications](features/services/screening.feature)

## Stream a Kerux film

The Rust `kerux` CLI publishes signed video editions, serves two independently curated catalogs, and streams selected MPEG-TS segments through an authenticated archive circuit. A member can play through FFplay or pipe the stream to FFmpeg. The walkthrough includes a generated audiovisual fixture, a one-second seek and a replay-safe metered statement. The media acceptance suite uses FFmpeg. [Playable walkthrough and service boundaries](docs/applications/kerux-streaming.md)

The hardening walkthrough follows a lost paid dispatch, resumes the same film at a second archive under a price ceiling, and exercises viewer credential rotation and independent grant withdrawal. It also reproduces a paced ten-minute screening with a concurrent seeker. [Recovery, archive exit and screening measurements](docs/applications/kerux-hardening.md)

## Participant-operated CAS

The file-sharing CLI streams Kerux indexed objects, discovers partial inventories through a peer-run DHT and buys verified ciphertext blocks under a reader-selected fee ceiling. Households receive posted lab credits for audited custody and acknowledged delivery. A participating reader can seed its cached blocks at its own price. [Run the three-household experiment](docs/architecture/cas-swarm-walkthrough.md) · [Paid swarm milestones](docs/architecture/paid-cas-swarm.md)

## Indexed Kerux screenings

[Play a film larger than 16 MiB](docs/applications/kerux-indexed.md) or [purchase a membership and buy delivery from households](docs/applications/kerux-indexed.md#buy-access-and-play-from-households). The [independent operator guide](docs/applications/kerux-operators.md) covers credentials and household permissions. [Run the exit trial](docs/experiments/kerux-exit.md) to compare a single delivery route and a swarm, check signed payments and reproduce the [screening plan](docs/applications/kerux-screening-plan.md). [Milestones](MILESTONES.md) record verified outcomes.
