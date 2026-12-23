# 0063. Keep publication signatures separate from private reading state

Accepted on 2026-12-21.

[ADR 0083](0083-feed-setup.md) amends the confirmation flow for an explicit post in a configured public feed.

Jo can follow a publisher without ever writing an edition. He may replace his reader after a withdrawal. A replacement that knows only the last document he read could mistake an older mirror response for a current release. Conversely, permission to sign an edition gives an editor no reason to read Jo's subscriptions.

## Decision

Use the [selected persona](0014-personas.md) and [publication SDK](../../src/publications/operations.rs) in the trusted host. Give the sibling desktop independent [agent options](../../runtime/tn-agent/src/policy.rs) for publication signatures and access to one dedicated private reading collection. Keep both outside the default notes policy. The credential, collection keys and management operations stay with the agent.

Permit the publication option to request signatures for the publication schema in the subject's own collections and the review schema in the subject's review collection. Bind approval to the network credential and the exact record, including the digest and length of a stream. Bind placement disclosure to its own assignment. Require a distinct decision for each public release, suspension, restoration, seed or further selection. A link to a [private recording](0061-desktop-file-access.md) discloses a relationship and grants no reader rights.

Scope private value access to follows, reading state and saved views in one collection selected by its GUID. Use a dedicated collection because the agent sees the same outer [private schema](0017-private-collections.md) when signing encrypted records. A manager creates the collection and handles key changes. A guest receives neither collection access nor reusable approval.

Check [mirror evidence](0047-public-mirrors.md) against the chosen network, item, schema, optional exact revision and observation age. Keep the verified history with the reader's data across package changes. Persist changes to a private follow even when the latest readable edition stays the same. A local historical copy retains its signed acceptance and cannot answer a fresh query.

## Consequences

The host can request a publication signature without receiving permission to open private follows. The agent cannot distinguish messages on an already authorized circuit. The [desktop](0057-desktop-intents.md) must still check each proposed effect, including disclosure of a subject to a service. The CLI and desktop use the existing IDS, Directory and agent protocols.

[ADR 0067](0067-publication-release-recovery.md) covers the approval and recovery of streamed selections and their public release. [ADR 0068](0068-individual-works.md) adds signatures for six work schemas in the separate works collection.
