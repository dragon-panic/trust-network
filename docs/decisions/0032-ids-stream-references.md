# 0032. Let the IDS return item data as a byte stream or an Archive link

Accepted on 2026-12-14.

[ADR 0043](0043-merkle-editions.md) supersedes the exclusion of layout from the publisher signature for Merkle editions.

Mira shares a recording. Her Identity Data Service (IDS) can stream it from local storage today and use an Archive provider tomorrow. Jo should be able to open the same share link both days. The choice of delivery belongs in the IDS service profile.

## Decisions

- Send each fresh [item request](0011-resource-links.md) to the [assigned IDS](0005-collection-resolution.md). The IDS checks access and returns one item with signed metadata and a single `data` field. The field contains either a byte stream served by the IDS or an Archive service link identifying the provider and content address.
- Keep the [existing signing roles](0004-profile-resources.md). The persona signs the item address, schema, revision, byte length and SHA-256 digest of the complete item data. The IDS signs its acceptance of that revision through the [existing receipt](../../crates/trust-protocol/src/resources.rs). The delivery provider, delivery link, block layout and transport framing stay outside the persona's signature.
- Hash the exact byte sequence the persona submits as item data. For a [private item](0017-private-collections.md) this is the sealed value. The recipient reconstructs those same bytes before opening it. A document containing links commits to the document bytes. Each linked item has its own commitment.
- The IDS chooses the form of `data` in its authenticated reply. A provider that streams bytes can implement the profile without Archive. A provider using Archive can arrange storage under its own terms. The profile requires no supplier-selection, replication or renewal interface.
- The [client](0008-participant-client.md) verifies the persona's signature and checks either delivery path with the same reader. It hashes the bytes in logical order as they arrive and verifies the final length and digest against the signed revision. Only a complete match verifies the item. Block checks alone establish no such result for a partial read.
- Opening an Archive link requires the usual [disclosure and spending approval](0012-action-execution.md). Archive takes a hash and the agreed fee. It receives no share link, grant or decryption key.

## Consequences

The IDS can repack a recording into different blocks or switch to direct streaming without asking Mira to sign again. If the IDS supplies a valid Archive link to a different recording of the same length, Jo's final digest check fails even when every block matches that link.

An application can list metadata without opening the stream. Files can describe several members in a share using its own schema. The IDS treats the item's payload as bytes and needs no knowledge of Files, codecs or encryption keys.

An unavailable Archive can prevent delivery while the item remains visible. A saved download can open offline with the necessary keys. Only the IDS answers a fresh request for the current item.
