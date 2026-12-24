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

## Watch a private topic

A workshop can give Jo permission to observe changes while allowing only the authors' IDS providers to announce them. Give a shared observer its own access decision. It learns the topic and activity of the publishers. The [topic handler](../../services/record-directory/src/topic.rs) uses its own journal at one provider. Ordinary lookup, trackers, peer replication and the public query admission window do not apply. A fresh network admission covers each request. The Directory checks the active topic permission on that request, including a retry or the next poll on an open circuit.

1. In the [SDK](../../crates/trust-client/src/directory/topic.rs), construct a `Topic` with the pinned network credential, owner GUID and a random 32-byte name. Distribute it privately. Open `authority.directory(&actor, provider)` under each participant's own credential.
2. As the owner, sign an `Access` decision naming the topic, provider credential, local actor GUID, revision, `announce`, `observe` and inclusive Unix deadline `through`. Send it with `set_topic_access`. Start each actor at revision 1. Replace both permissions at each successive revision. Clear both and set the deadline to zero to revoke. The owner needs an explicit decision to read or announce too. Keep the exact signed decision for retries. A superseded decision is stale. Each topic has room for 1,024 actor histories, including revoked actors.
3. As an authorized publisher, use `topic.record(publisher, channel, Some(marker), revision, issued, expires)`, sign the returned record and call `announce(topic, &record)`. Use a channel-specific opaque marker. Keep collection indexes, keys and message bytes out of it. One publisher has one slot. Renew within the [ordinary replay window](#publish-and-withdraw). A null marker withdraws the advertisement. It says nothing about a photo or a reply.
4. As an observer, call `lookup_topic(topic, channel, None)`. Pass `page.body.continuation()?` into successive calls until absent. Verify the full snapshot before keeping its final cursor. The SDK checks the Directory signature, fresh challenge, observer, current source credentials, publisher signatures, expiry and channel binding. Only follow sources that satisfy the channel's own policy. A provider can omit a source. Use an authorized source list wherever completeness matters.
5. Start `watch_topic(topic, channel, cursor)`. Each `poll()` asks for up to 16 changes. More can be ready when `page.body.more` is true. A retry before acknowledgement starts at the same position. Fetch and verify the relevant source pages, persist each source's position, then save the cursor returned by `acknowledge()`. A lost reply can repeat notices. Deduplicate at the source. Call `cancel()` or drop the watch to stop polling. The Directory keeps no subscription worker.

A missing cursor is an explicit gap. It can follow a change of observer, access revision or provider, a changed snapshot continuation, an expired unread hint or more than 64 intervening changes. Repeat the authorized lookup and check saved sources. A verification failure or an unavailable source also leaves coverage unresolved. Do not advance past a failed page. A replacement Directory needs new permissions and renewed announcements. An unknown author who went silent before replacement can be absent from every result. See the [65-writer comparison](../experiments/topic-watch.md) and [decision record](../decisions/0094-topic-watch.md).

### Verify the topic records

Use the [signed JSON convention](../protocols/authorization.md#signed-claims). For each hash below, take SHA-256 of the compact UTF-8 JSON array with actual values substituted. The [wire types](../../crates/trust-protocol/src/directory/topic.rs) define the field order.

| Statement | Signer | Body in order |
| --- | --- | --- |
| `directory/topic-access/1` | Topic owner | `topic, provider, actor, revision, announce, observe, through` |
| `directory/record/1` | Source | Ordinary record. Both publisher and record GUID identify the source. |
| `directory/topic-page/1` | Selected Directory | `request, observer, cursor, more, records` |

The topic contains `network, owner, name`. Its key hashes `["directory/topic/1",topic]`. A live record carries the 32 bytes of the hash of `["directory/channel/1",key,channel]` followed by the 32 marker bytes. The channel address itself stays local. The Directory sees the binding, marker, caller, topic, publisher and timing. Someone who guesses a channel address and knows the topic can test that guess.

An authorized publisher can sign an unrelated marker. The SDK checks at most 16 publisher signatures and resolves at most 16 sources before returning a page. A bad channel binding blocks that page. Withdrawing the publisher's permission stops new announcements. Recovery can require fresh lookup after the entry expires. Keep saved source references available during the interruption.

The request variants are `SetTopicAccess`, `Announce` and `TopicReadV1`. The last takes `topic, challenge, mode` with a fresh GUID challenge. Use query mode `Lookup` with null or the previous publisher and snapshot cursor pair. Use subscription mode `Watch` with a saved cursor. The page's request field hashes `["directory/topic-read/1",read]`. Check the observer credential and expected Directory signer independently. A gap has a null cursor, no records and no continuation.

Reproduce the [independent signed example](../../interop/topic.py) and check the verifier from the repository root.

```sh
python3 -B interop/topic.py | cmp - interop/topic.json
cargo test --locked --offline -p trust-protocol --lib independent_topic
cargo test --locked --offline -p trust-record-directory --lib topic::
```
