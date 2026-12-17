# Directory records

Use `directory/1` to find signed values under a 32-byte key. A reader chooses a provider by GUID, resolves its current credential through the [IRS](directory.md) and opens one authenticated circuit. The provider can answer locally or consult peers. Everyone consulted can learn the key. Anyone admitted to this service can look up a known key. Keep secrets out of records.

## Publish and withdraw

Sign a [Record](../../crates/trust-protocol/src/directory.rs) under `directory/record/1` with the normal [signing implementation](../../crates/trust-crypto/src/lib.rs). Bind the pinned network GUID, key, publisher GUID, record GUID, positive revision, issue and expiry times in Unix seconds and value. Bytes encode as a JSON array. A publication carries up to 2,048 bytes, including the empty array. A withdrawal carries null. Issue no later than the provider's clock. Expiry must be later than issue and at most 86,400 seconds away from issue.

The [SDK](../../crates/trust-client/src/directory.rs) opens `authority.directory(&signer, provider)`. Call `publish(&signed)` or `withdraw(&signed)` as the publisher. A successful response identifies the signed record by digest. Save the statement to retry it exactly after an uncertain reply. To change, renew or withdraw a record, increase its revision and keep the same key, publisher and record GUID. Issue time cannot decrease. Another publisher can use the same record GUID independently.

The [reference provider](../../services/record-directory/src/lib.rs) journals decisions per key. Each key supports 64 local slots. Expired versions and withdrawals remain effective against replay through the maximum lifetime of an older value. Reusing a slot after this window still requires a fresh, unexpired signature. A key replacement requires signing new publications with the current recognized credential.

In the [65-supplier trial](../../features/services/archive_popularity.feature) the last publication received a refusal. The supplier could still sell the block on a direct request. A bounded search across the first two pages found 32 offers. A buyer that wants more can request up to four pages to see all 64 local slots.

## Read a page

Start with `lookup(key, None)`. Pass each returned `next` cursor to the next call until absent. Each page contains at most 16 live records ordered by publisher and record GUID. Pages are independent observations. The SDK verifies signatures, key, network, order and lifetime. The application decides what the bytes mean and verifies any offer with its issuer.

- A complete empty page means this provider found no further live values in its view.
- A page with `complete == false` can contain verified results. Some searches failed, exhausted the hop limit or returned unverifiable evidence.
- If the chosen provider is unreachable the call fails. A conflicting pair of signed versions with the same revision also fails resolution.

Records propagate eventually. A provider may miss a recent publication or withdrawal. Acceptance commits locally. The provider tries to replicate to up to three nearby peers. An identical retry can repair a missed replica. The provider follows up to 24 peer queries, choosing the nearest GUID hashes by XOR distance and receiving up to four neighbors per response. These internal queries are the operator's cost. The client receives no referrals. An advertisement alone cannot establish availability.

## Run a provider

With [home running](../applications/tn-node.md), use a separate private home and the public network pin. For example, from the checkout with the executables on PATH and the default participant home, run

```sh
tn-node --home "$HOME/.tn-records" directory --network "$HOME/.tn/networks/home"
```

Review enrollment at the network console. The operator process prints its GUID and credential. Keep stdin open. Use `tn network permit home CALLER_GUID DIRECTORY_GUID` for each caller and approve on the console. Enrollment creates no IDS assignment. Stop with EOF. Restart with the same private home, pin and path to reuse the key and journal. Protect the unencrypted operator key with the same precautions as the network wallet.

For a peered deployment, enroll both homes and restart each with `--peer OTHER_GUID`. Repeat the flag for additional peers. Configure peers mutually and permit the corresponding circuits in each direction. A reader only needs admission to its selected provider. See the [outside client trial](../../features/services/record_directory.feature).

## Local tracking

The separate `tracker/1` profile serves only its own records. Open `authority.tracker(&signer, guid)` to resolve the registration and use the same signed records, pages, replay window and 64 slots per key. The [wire types](../../crates/trust-protocol/src/directory.rs) wrap each request and success in `Local`. The query `Health` returns `Healthy` or a signed overload notice. No operation runs a peer search or writes a replica.

An Archive computes the key with SHA-256 over the concatenation of ASCII `tracker/key/1`, the preferred GUID in lowercase hyphenated ASCII and the 32 raw bytes of the ordinary availability, group, resource or [Merkle root offer key](archive.md#discover-a-pinned-root). Use the first 16 digest bytes as the record GUID. A fallback takes that same key. The [independent vectors](../../interop/archive_trackers.py) demonstrate the exact signing order.

A full key returns `Full`. Admission failure returns a refusal. A busy service signs `tracker/busy/1` with the network GUID, optional scoped key, issue time and exclusive retry time. Require the current tracker credential, matching network and scope, and a live interval of at most 60 seconds. A null key covers the whole service. An empty page says nothing about overload. See [operator configuration](../applications/tn-node.md#run-a-local-tracker).

## Read a public copy

Open `Authority::directory` with an admitted signer and a chosen Directory. Call `discover` with a [public scope](../../crates/trust-protocol/src/public.rs), maximum age in seconds and persistent history for the pinned network. A scope names a credential by subject or an edition by item and expected schema. The key is SHA-256 of compact JSON containing the versioned domain, network and coordinates. The Directory keeps these answers separate from ordinary records and supplier advertisements. It returns small evidence inline and larger evidence by SHA-256 digest. The [client](../../crates/trust-client/src/directory.rs) retrieves a bundle on the same circuit and checks the digest, scope, signatures and deadlines. Persist history before displaying a new result.

On a miss the operator asks up to four configured peers for local copies and can contact the pinned IRS and assigned IDS. It needs circuit permission to reach each provider. One request at a time refreshes a key. The operator bounds concurrent fills at eight and holds up to 256 scopes and 256 bundles in memory. Eviction or an incomplete reply can require a retry. Only an explicit seed command from the subject, operator or configured peer journals original evidence. A seed cannot extend either issuer's five-minute deadline. The ordinary 24-hour advertisement lifetime remains separate. Seeded suspensions remain in the journal through restart. Discovery alone keeps a volatile cache. A restart or eviction can lose that cache, so a reader must keep its own history.

The provider limits bundles to 256 KiB and the transport time for a fill to 30 seconds, including up to 15 seconds per authority. Peer queries request local stock only. During a signed refusal the operator can use those peers or a still-valid local answer. A failed fill has a two-second local retry interval. Network timeouts apply to that operator and key. The [breaker](../../services/record-directory/src/breaker.rs) checks service-wide and scoped deadlines together and adds zero to two seconds of jitter. It allows one probe and increases capacity over five seconds after success. The [wire guide](../protocols/publications.md) defines the signed limits.

A verified suspension supersedes a release. A missing result says nothing about withdrawal. The CLI remembers verified sequence numbers and decision digests per context. A reader who has never seen the suspension can still accept an earlier observation until its deadline. Use a fresh [public read](../applications/publications.md#release-an-inline-selection) when that matters. A separate [admission window](../decisions/0048-public-query-admission.md) limits reuse of an open circuit.
