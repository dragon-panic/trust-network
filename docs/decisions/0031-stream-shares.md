# 0031. Keep shares in the IDS and use Archive as a market for blocks

Accepted on 2026-12-14.

Mira shares a recording with Jo and includes it in a collection for Lee. A household holds the encrypted blocks. A second household offers to serve a few of them more cheaply. Neither household needs to know who can open the recording or how many times Mira has described it. Jo should be able to buy blocks from either household without asking Mira to authorize a new supplier.

## Decisions

- **The persona owns the share.** The [IDS](0004-profile-resources.md) is a network service hosting the owner's collections. Within a network, the owner's identity, collection and item key address the share. Two installations authenticated as the [same persona](0014-personas.md) address the same resource. The owner can delegate supported operations to a different persona at item or collection scope. Ownership stays with the original identity.
- **The host manages [local storage](0034-sandbox-storage.md).** Keep source paths, cache state and downloads out of the share and its permissions. Applications exchange resources through services. Private working files stay in their originating sandbox. Reading the index starts no file transfer. Removing a downloaded copy leaves the share intact.
- **Archive stores and serves blocks by hash.** A customer can buy retention for a set of blocks. A buyer can obtain any available block under the provider's delivery terms. These transactions can have different customers and providers. The provider checks the hash, availability and commercial terms. Its interface and journal carry no share identifiers, links, audience lists, decryption keys, share permissions or share withdrawals. It never consults the Identity Data Service (IDS) to decide a block request.
- **Content-addressed storage (CAS) defines the stream.** The client interprets the [encrypted index](../../capabilities/content-addressing/src/lib.rs), verifies each block and reconstructs the bytes. Functional metadata includes logical length, MIME type and author identification for clearing. Bind author evidence to the stream. The person signing a share might be someone else. The applicable agreement determines what evidence [clearing](../../services/clearing/) accepts.
- **A share is a [signed IDS item](0004-profile-resources.md).** Its revisions describe a stream or collection, audience, access terms, encryption information and protected key material. Reference reusable CAS roots directly. Use a CAS composite for one concatenated stream and IDS membership for individually selectable entries. Support [exact and stable addresses](0011-resource-links.md).
- **Share access governs disclosure.** The IDS enforces record access. The publisher controls [key release](0018-private-readers.md). Send [withdrawals](0007-service-revocation.md) only to the parties that actually grant access to the record or release keys. No share operation changes a block contract. Buying storage or delivery conveys no decryption key.

## Consequences

Mira can edit a description or stop sharing while every block provider is offline. Storage can outlive every share. An active share can also outlive the last available copy of a required block. The app reports publication and availability separately. A correction to functional CAS metadata creates a new root. Identical bytes can have different authorship evidence.

Stopping a share ends future access through that publication once the relevant withdrawals take effect. Anyone who retained the root and key can still obtain available blocks and decrypt them, even for the first time after withdrawal. Protect future content with fresh keys when excluding a former reader. An exact address detects a changed revision but cannot guarantee the old revision remains available.

The [Archive profile](../services/archive.md) supports direct block orders. The [paid custody profile](../../capabilities/swarm/src/delivery.rs) uses the same signed delivery quote with separate evidence of funding and verification. The [pre-release rule](0006-pre-release-compatibility.md) allows replacing obsolete contracts directly.
