# Service resolution, IDS resources and the Archive block market

**Verified on local IPC · 14 December 2026** · [IRS service registration](../docs/decisions/0035-irs-service-registration.md) · [IDS item data](../docs/decisions/0032-ids-stream-references.md) · [Directory](../docs/decisions/0033-record-directory.md) · [Block market](../docs/decisions/0031-stream-shares.md) · [Files application](file-sharing.md)

Mira publishes a 32 MiB recording. She sends Jo a share link that identifies an item in her Identity Data Service (IDS). Jo requests the item from the assigned IDS. It checks access and returns the signed revision with an Archive link. Jo's client fetches the recording directly from Archive. Tomorrow the IDS can return a different supplier for the same revision.

**First working result** — read the same signed item twice through the SDK. First the IDS streams the payload itself. Then it returns an Archive link. The caller reads identical bytes with the same item address, revision and signatures. Use a zero-price fixture. Directory discovery, multiple suppliers and paid retention can follow independently.

## Who does what

| Participant | Decision |
| --- | --- |
| Publisher | Choose encryption, key recipients, retention requirements and maximum cost. Sign the resource revision. |
| IDS | Enforce access, maintain item metadata, sign acceptance and choose how to deliver the data. |
| Archive | Offer retention and delivery of blocks by ciphertext hash. Issue separate evidence for each transaction. No share IDs, links, decryption keys, audiences, retrieval grants or delivery permits. |
| Identity Resolution Service (IRS), `identity-directory/1` | Resolve a GUID to its recognized credential and public services. Answer collection assignment requests separately under their visibility rules. |
| Directory, `directory/1` | Accept signed, expiring records from multiple publishers under one key. Resolve lookups on the caller's behalf. Archive availability is the first use. |
| Reader's client | Verify the metadata and expose the same reader for either form of data. Enforce the buyer's budget. |
| Application and host | Applications exchange data through service resources. The host manages [sandbox storage](sandbox-storage.md), caching and synchronization behind that interface. |
| Clearing and payment | Check performance evidence and settle funded obligations. Keep retention and delivery accounts separate. |

The **share link** addresses the persona's IDS item. The **Archive link** in an authorized reply tells the client where it can fetch bytes for that revision. A request for a block needs only its hash and payment under the supplier's terms. Never forward the share link to Archive.

Operators can host IDS, Directory and Archive independently or together. Mira's supplier can advertise a block without running a directory. Jo can buy directly from a known supplier even when every advertising directory is offline. Personal indexes, independent catalogs, link redemption and the Files UI remain separate.

## From a block hash to a supplier

| What Jo has | Next request | What Jo learns |
| --- | --- | --- |
| A block hash alone | Ask a chosen `directory/1` provider for advertisements | Candidate supplier GUIDs |
| A supplier GUID from an advertisement or an Archive link | Ask the pinned IRS to resolve that GUID | Recognized credential, public profiles and their connection methods |
| A verified endpoint for the desired profile | Open a circuit to the supplier | Whether the supplier admits Jo, has the block and will serve it at an acceptable price |

An Archive link skips the first step. A share link starts with the assigned IDS because it addresses a persona's item. Neither path requires the Archive supplier to host a descriptor collection.

## Replace the contracts directly

Follow [ADR 0006](../docs/decisions/0006-pre-release-compatibility.md). Ship one block market contract. Retire both Archive retrieval grants and swarm delivery permits. Assign the revised [service profile](../docs/decisions/0003-authorization-intent.md) its own version and support only that version. Omit compatibility modes, fallback calls, data converters and cross-version tests.

Move the existing IRS vocabulary to `identity-directory/1` in the same change that assigns `directory/1` to the key-value service. Retire the public `tracking/1` profile. Keep `kerux/directory/1` separate. Provision fresh test homes and credentials so that no old descriptor or permission acquires a new meaning. Verify that independent implementations agree on the new wire format, that a restart replays current records correctly and that key rotation preserves accepted evidence. IDS item permissions and application key release remain separate.

## Starting point

- [IRS service registration](../features/network/service_registration.feature) works independently of IDS placement. The SDK verifies the selected profile and endpoint before opening the circuit.
- [Signed item data](../features/services/item_data.feature) uses one SDK reader for direct frames and Archive links. The [CAS codec](../crates/trust-cas/) uses injected block I/O.
- [Archive](../docs/services/archive.md) buys and sells by hash. [Independent buyers](../features/services/block_market.feature) work with the IDS offline, with optional availability lookups through the [record Directory](../features/services/record_directory.feature).
- The [dependency checks](../tests/architecture/check.py) exclude Archive and record Directory implementations from IDS, and provider storage from the SDK. The [local transport](../docs/architecture/transport.md) supports separate processes with shared IPC access. Use that boundary for the first trials. Cross-device transport is separate work.

## Work in order

### Resolve a service without an IDS account

- [x] Update the [profile catalog and network descriptor mapping](../crates/trust-protocol/src/profiles.rs), [permission tests](../tests/integration/authorization.rs), fixtures and [profile guide](../docs/protocols/service-profiles.md) together. Verify that `network` resolves to `identity-directory/1`. Keep IRS operations such as `ResolveCollection` and `PermitLookup` exclusive to that profile. Reject requests and signed permissions presented to the wrong service, including the shared operation name `Withdraw`.
- [x] Separate [enrollment](../services/directory/src/lib.rs) from optional IDS placement. Enroll a service with proof of key control, recovery choice and operator approval. Accept registrations for any supported service profile without requiring a storage offer. Preserve the personal network's ability to provision an IDS collection when requested.
- [x] Define signed service registrations in the [resolution contract](../crates/trust-protocol/src/resolution.rs). Bind network, offering GUID, credential revision, exact versioned profile, connection methods and registration revision. Support multiple profiles at one endpoint or separate endpoints. Bound record count and encoded size. Keep prices, detailed descriptions and customer relationships out of this public set.
- [x] Add registration, replacement and withdrawal to `identity-directory/1`. Serialize decisions in the subject's stream. Reject stale or conflicting updates, support identical retries and retain withdrawals across restart. Stop returning registrations signed under a replaced key until signed again. Keep collection assignment revisions independent. Importing a [peer key](../docs/decisions/0026-scoped-federation.md) alone imports no routes.
- [x] Return the credential and public registrations together in the signed, nonce-bound `Resolve(subject)` answer. Keep private collection visibility and [assignment checks](../crates/trust-client/src/routing.rs) intact. Bootstrap the IRS from the trusted attachment. Require no general Directory lookup to reach it.
- [x] Update [SDK resolution and channel opening](../crates/trust-client/src/lib.rs), [operator registration](../tools/tn-node/) and [participant preferences](../applications/tn/src/preferences.rs). Select by GUID and exact profile. Verify the current key and signed registration before interpreting a connection method. Preserve explicit descriptor pins. Retire mandatory IDS route publication and lookup without a fallback to stale descriptors.
- [x] Bind the selected service profile separately from the circuit protocol in authenticated dispatch. Route a shared endpoint to the exact handler. Preserve [network admission](../services/circuit/src/lib.rs) and per-operation authorization. Refuse absent profiles, unsupported methods and credential mismatches before sending application data.

**Check** — start with a pinned IRS, an admitted caller and a provider with no IDS assignment. Resolve and call a test service with all IDS processes stopped. Exercise two profiles sharing one endpoint, move just one to a new endpoint, withdraw it and restart. Verify the remaining profile still works. Test a replayed reply, key rotation, denied admission and a missing profile. Repeat with Archive in step 2. Trace zero IDS calls for supplier resolution.

### 1. Define item data in the IDS service profile

Extend the existing [Read operation](../crates/trust-protocol/src/profiles.rs) with one result shape. The notation below describes the interface. A byte stream can span many transport frames.

```text
Read(item) → Item { metadata, data }
metadata   = persona-signed { item, schema, revision, byteLength, sha256 } + IDS acceptance
data       = ByteStream | ArchiveLink(service, root)
```

- [x] Define the revised IDS profile and [shared types](../crates/trust-protocol/src/resources.rs) together. Have the persona sign the length and SHA-256 of the exact payload with the item address, schema and revision. For private values hash the sealed bytes submitted to IDS. Keep the payload digest distinct from the signed record digest used by exact links and the CAS root used for delivery.
- [x] Verify the owner signature and IDS acceptance. Feed both delivery forms through one byte counter and incremental hash in logical order. Reject excess bytes, early termination and digest mismatch. Report a successful full read only after the final check. A cancelled read or an isolated range leaves whole-item verification incomplete.
- [x] Start with an IDS that streams bytes itself. Handle empty data, small inline values and bounded frames beyond the inline value limit. Expose one SDK reader with cancellation and integrity checks. Keep [private data](../docs/decisions/0017-private-collections.md) encrypted through delivery. Leave member lists and application links to the payload schema.
- [x] Keep listing and change notifications independent of payload transfer. Permit metadata inspection before consuming data. Never follow an Archive link just to preview an item.

**Check** — read an empty value, a small document and a recording larger than a transport frame with no Archive or Directory installed. Verify both signatures. Reject truncated or substituted data. List the items without transferring the recording.

### 2. Store and retrieve a block with no share present

- [x] Define the versioned Archive market [profile](../crates/trust-protocol/src/profiles.rs) and [contract types](../crates/trust-archive-contracts/src/lib.rs) before wiring clients. Buying retention and buying delivery are separate operations. Begin with zero-price offers. Once connected, a buyer needs only the hash of an available block and payment of the quoted fee.
- [x] Remove grant issuance, renewal, lookup and revocation from the block services, SDK, CLI and wire types. Update both providers, [file inspection](../applications/trust-share/README.md), audit, swarm, Kerux, tests, vectors and guides together. Keep membership and key issuance with their respective issuers.
- [x] For retention, quote an exact set of hashes and sizes for a term. Stage bounded uploads under a stable agreement ID. Verify each hash before accepting it. Finish with a signed inventory receipt only for complete coverage of the agreed subset. Recover identical retries, reject conflicts and reclaim abandoned staging. Preserve blocks needed by overlapping contracts.
- [x] For delivery, check presence, request an expiring quote by hash and fetch under the accepted terms. Support a provider that knows only one block. No stream root, original deposit contract, share credential or viewer allowlist is needed from the buyer. Never consult a publisher’s IDS record to authorize a block purchase.
- [x] Cover both CAS sizes. The [Rust implementation](../services/archive/src/lib.rs) and [Python host](../interop/archive.py) accept batches of up to 512 blocks of at most 262,144 bytes in 131,072-byte fragments. The [custody inventory](../crates/trust-custody/src/lib.rs) accepts 4,096 entries. Use bounded batches and verify complete coverage across receipts. Test worst-case encoded messages against the 1 MiB frame limit, including framing and encryption overhead. Fragment safely where necessary.

**Check** — register an Archive identity with no IDS collection. Using only the network attachment, caller credentials, supplier GUID and block hash, resolve its market profile and buy one block with IDS and the general Directory offline. Verify the profile exposes no grant or permit operations. Repeat with a different admitted buyer. Both verify identical ciphertext. Neither receives a key. Run the same contract against independent providers. Lose a finalization reply and restart without a second obligation.

### 3. Exercise the Archive link alternative

- [x] Let the IDS return `ArchiveLink(service, root)` instead of streaming the same payload. Use an existing verified deposit from step 2. Resolve the supplier GUID and Archive profile [through the IRS](#resolve-a-service-without-an-ids-account). Keep Archive placement and any storage purchases inside the provider's implementation. No extra IDS operation is required.
- [x] In the SDK, open the link through the Archive client under the caller's approved terms. Reuse [CAS traversal](../crates/trust-cas/src/read.rs) with injected block I/O. Check the payload against the same signed metadata as in step 1. Keep Archive stores and provider code outside the SDK and IDS domain.
- [x] Exercise [the same persona on two installations](file-sharing.md#first-use-on-another-installation). Rediscover the collection and edit a description with Archive offline. Give another persona [item access](../docs/decisions/0025-item-readers.md) and the required keys. Verify it can read that item without listing the collection or editing the description.

**Check** — deliver the same bytes directly and through two different CAS block layouts. All three must verify against one persona signature. Substitute a valid Archive containing different bytes of the same length. Its block checks must pass and the item check must fail. Denied reads disclose neither bytes nor a link. With IDS offline, open a saved download and fail a fresh item request.

## Provider and delivery work beyond the IDS profile

These checks cover the block market independently of the IDS profile. An IDS can implement direct streaming alone.

- [x] For the personal network trial, let the operator host Archive alongside the IDS with its own credential, storage limits and lifecycle. When the IDS undertakes retention, have its implementation coordinate placement and retries. Keep retention receipts separate from signed item acceptance. Reuse a successful deposit if the item write needs retrying.

### 4. Resolve signed records through one directory provider

- [x] Define `directory/1` with `Publish`, `Lookup` and `Withdraw`. Specify signed encoding, bounds and expiry. Scope revisions to (key, publisher, record ID). Preserve other publishers' values. Accept identical retries, reject conflicting revisions and retain withdrawal evidence through the replay window. Keep values opaque to the service.
- [x] Give the directory its own credential, home and endpoint. Start with a local store. Then move the existing distributed hash table (DHT) lookup behind that endpoint. Use directory peers independent of storage offers. Keep routing, forwarding, replication and their costs with the provider. Bound internal work. Expose neither a public `dht/1` profile nor referrals in this release.
- [x] Return bounded pages of resolved records from the chosen provider. Distinguish an empty result, incomplete resolution and failure. Document eventual consistency. A lookup can miss a recent publication. An empty answer proves nothing about other directories or actual block supply.
- [x] Let an Archive operator publish signed availability under a key derived from the ciphertext hash and an Archive namespace. Support several directories. Keep provider identity and offer references in the opaque value. Verify advertisements in the SDK, resolve each selected supplier's current endpoint through the IRS and check presence and terms directly. A stale advertisement cannot restore a withdrawn service route.

**Check** — run the same outside client against a local store and a directory that must contact another node. Observe one public lookup for a single page and no client connections to routing peers. Publish two suppliers for one hash, withdraw one, replay its earlier record and expire the other. Repeat with an unrelated opaque value. Interrupt forwarding and verify the failure remains distinct from an empty answer. Stop the directory and buy directly by hash.

### 5. Open a stream through the SDK and fetch from several providers

- [x] For Archive-backed reads, verify and pin one signed revision and root for the session. Return a sequential reader with range access, progress, cancellation and explicit failure states. A later update cannot splice bytes into an open stream.
- [x] Let the host reuse verified blocks after authorizing the resolved stream. Fetch missing blocks from the linked provider. For independent block purchases, the client can also use known suppliers or approved Directory lookups. Bound disclosure, time and spending. Neither path can select a different item revision.
- [x] Adapt the [scheduler](../capabilities/swarm/src/download.rs) to independent client connections. Fetch the required index pages, then schedule distinct missing data blocks concurrently across eligible suppliers. Bound the window, memory and read-ahead. Preserve output order and repeated logical positions. Verify every ciphertext hash and authenticate each block before exposing plaintext.
- [x] Recover from a disappearing or dishonest provider within the approved budget. Distinguish an unavailable IDS, a missing key, missing coverage, corrupt bytes and exhausted funds. Report verified progress and the missing address. Recheck cached blocks after restart. Resume from the same pin without redownloading verified content.

**Check** — distribute overlapping subsets among three providers. No single provider has the complete recording. Take the original supplier offline after discovery. Fetch a range and the full stream with observable overlap across two providers. With an empty reader cache, remove the final copy of a needed block and verify a precise, recoverable failure. Compare output byte for byte.

### 6. Pay for custody and verified delivery independently

- [x] Adapt [retention](../capabilities/swarm/src/retention.rs) and [delivery evidence](../capabilities/swarm/src/delivery.rs) to the hash market. Use separate offer, order, funding, performance and settlement references. Bind each quote to provider, hash, size, price, payout destination and deadline. Verify evidence before settling. A paid retention period can earn its installment with zero downloads.
- [x] Replace lab wallet access with [agent-backed signing](../docs/decisions/0013-participant-signing-agent.md) and independent provider connections. Define narrow approvals for storage and retrieval, including payer, authorized total and expiry. Never sign arbitrary orders or let a record decide who pays.
- [x] Reserve against one durable spending ceiling before parallel dispatch. Include index pages, probes that transfer bytes, speculative reads and retries. A lost reply after dispatch remains uncertain. Reconcile or obtain separate authorization before buying again. Retry saved evidence idempotently and verify one posting per obligation. Release unused reservations under their actual terms.

**Check** — race two orders for the final credits, drop replies before verification and after posting, cancel mid-read and restart each actor. Reconcile every reservation, charge and payout. A bad block earns no verified delivery fee. A reader with only enough funds for index pages stops before purchasing data.

### 7. Let the reader's operator cache and resell blocks

- [x] Keep the [host's local CAS](sandbox-storage.md#4-connect-optional-network-services) usable without Archive. A download or player pin creates no provider inventory, advertisement or retention obligation. Require explicit operator selection for eligible service blocks. Exclude private sandbox files. Track provider commitments independently of application pins.
- [x] Let an operator offer a local Archive cache with explicit storage, eviction, pricing, bandwidth and advertisement policies. A client can select it or bypass it. Retain only verified ciphertext received through an approved transfer or independently acquired by the operator. Never infer demand by opening private IDS records.
- [x] Serve cached blocks by hash. Publish expiring directory records for selected holdings. Withdraw those advertisements on eviction. Protect active retention commitments. Keep opportunistic cache space distinct from promised storage.
- [x] Bound upstream work for repeated requests. Coalesce concurrent misses when the cache operator takes responsibility for upstream purchase. Record upstream and downstream orders separately. Fund each upstream order once from the operator’s account. Each reader pays only for the local delivery they accepted. Disclose that co-hosting can correlate timing, participants and hashes.

**Check** — Jo and Lee use separate homes with empty client caches. After Jo's transfer, Lee obtains the same range from the nearby provider with zero upstream payload bytes for retained hits. Verify the operator's costs and receipts. Evict one uncommitted block, confirm fallback and repeat with caching disabled. Neither reader needs to reveal a key.

### 8. Prove portability and measure the benefit

- [x] [Move the IDS collection](../docs/services/identity.md#move-a-collection-and-reopen-it) while keeping the block suppliers. Then replace the suppliers without editing the resource. Verify signatures, exact pins, current assignment and new reader permissions independently. An offline read of a cached revision must identify its freshness.
- [x] Document backup coverage for signed references, ciphertext, keys and live storage terms separately. Restore the IDS with one component missing at a time. Never report a complete restore solely from a verified collection checkpoint.
- [x] Compare one supplier, a cold swarm and a warm nearby cache on the same encrypted fixture and requested ranges. Record time to first verified byte, elapsed time, peak memory, payload and index bytes per supplier, upstream bytes, duplicate transfers, cache hits and total costs. Repeat with one supplier lost. Report tradeoffs and failures alongside timings.
- [x] Measure lookup latency, internal hops, bytes and provider costs separately from block transfer. Revisit optional referrals only if the measurements justify shifting work and disclosure to consumers.

**Check** — replace the publisher's Archive without changing the IDS revision. Move the IDS again with all Archive providers offline. Restore one supplier and finish a previously interrupted read. The pinned reference must still verify.

**Extended trial** — an outside client can reopen, seek, resume and verify a large Archive-backed resource. A second reader can benefit from the first transfer. Demonstrate both a standalone resource and an attachment in a structured document without importing Files or Kerux.

## Verification and handoff

The [independent SDK consumer](../tests/architecture/consumer/) verified direct and repacked delivery, followed an exact attachment in a structured document, read the final 37 bytes, interrupted a copy after 8,192 bytes and verified all 1,600,000 bytes on a new circuit. The test rejects duplicate cache purchases. The [operator scenarios](../tests/acceptance/block_market.rs) also move the collection with the supplier stopped and exercise independent cache fill and eviction. The [recovery trial](../experiments/network/recovery.py) checks missing and restored payloads.

The [market measurements](../docs/experiments/block-market.md) record two runs and the costs of discovery. Personal services use zero-price terms. The [custody trial](../experiments/storage/agent-market.py) checks signed paid orders without access to participant wallets. The [independent exit verifier](../experiments/media/verify-exit.py) checks supplier loss, resale and settlement. [Files](file-sharing.md#verification) uses local IPC and separate participant homes.

The workspace run passed all 219 scenarios and 887 steps across 38 features. The separate architecture run checked the dependency graph, individual package builds and external client. The focused item run also covers the interrupted document attachment.

Reproduce with the [offline launcher](../tests/sandbox/README.md) from the repository root.

```sh
"$HOME/.local/bin/tn-ipc-test" architecture
"$HOME/.local/bin/tn-ipc-test" spec features/network/key_recognition.feature features/network/networks.feature features/network/collection_resolution.feature features/applications/personal_network.feature
"$HOME/.local/bin/tn-ipc-test" spec features/services/resource_access.feature features/services/identity_resources.feature features/network/collection_exit.feature
"$HOME/.local/bin/tn-ipc-test" spec features/services/archive.feature features/services/archive_interop.feature features/services/cas_swarm.feature features/applications/file_sharing.feature
"$HOME/.local/bin/tn-ipc-test" spec features/network/service_registration.feature features/services/record_directory.feature features/services/block_market.feature features/services/item_data.feature
"$HOME/.local/bin/tn-ipc-test" spec features/applications/recovery.feature features/applications/paid_media.feature
"$HOME/.local/bin/tn-ipc-test" experiment experiments/storage/agent-market.py experiments/media/verify-exit.py experiments/storage/measure-market.py experiments/storage/cas-discovery.py
"$HOME/.local/bin/tn-ipc-test" workspace
```
