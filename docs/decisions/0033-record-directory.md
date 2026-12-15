# 0033. Let a record directory resolve lookups for its callers

Accepted on 2026-12-14.

Jo needs to find suppliers for a missing ciphertext block. The initial swarm client followed referrals and trackers identified neighbors by storage offers. That makes running a lookup service depend on offering storage. It also makes Jo responsible for knowing how providers divide up the key space.

## Decisions

- Use `directory/1` for the general key-value service. Its public operations are `Publish`, `Lookup` and `Withdraw`. Rename the [Identity Resolution Service](0005-collection-resolution.md) profile to `identity-directory/1`. The IRS retains sole authority over recognized keys and collection assignments and resolves [public service registrations](0035-irs-service-registration.md).
- Reassign the name once under [ADR 0006](0006-pre-release-compatibility.md) with fresh installations. This is a pre-release exception to the [profile version rule](0003-authorization-intent.md). Keep the services' credentials and signed record formats distinct. Never interpret an IRS permission as authority over directory records.
- Allow several publishers under one key. Each controls only its own records. Bind the key, publisher, record ID, revision, expiry and opaque value to the signature. A signed withdrawal supersedes one publisher's record. Reject stale revisions and preserve withdrawal evidence until superseded values can no longer reappear unexpired.
- The selected provider resolves a lookup and returns records. It handles any forwarding, replication and routing within its own service terms. A local database and a distributed hash table (DHT) can serve the same client. Keep peer discovery, routing tables and replication protocols private to the implementation. Defer client referrals until measurements justify exposing them.
- Allow eventual consistency. Distinguish an empty answer from incomplete resolution or failure. Even a successful lookup describes one provider's view. The caller verifies records and interprets their values. The directory cannot guarantee that a publisher still offers the advertised service.
- Use [Archive](0031-stream-shares.md) availability as the first application. A supplier can advertise through one or more directories without operating one. A [reader](0032-ids-stream-references.md) can approach a known supplier directly. A directory operator needs no blocks or storage offer.

## Consequences

Jo can choose one provider and agree to the cost of a lookup without negotiating with its peers. The provider bears the cost of any internal queries. It and any peers it consults may learn the lookup key. Jo can limit disclosure by using known suppliers or selecting which missing hashes to disclose.

Withdrawing an advertisement changes discovery. A buyer who knows the supplier and hash can still buy an available block at the quoted price. Losing a directory leaves the signed IDS reference and the storage agreement intact.

The [acceptance scenarios](../../features/services/record_directory.feature) exercise this boundary with separate service processes.
