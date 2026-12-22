# 0036. Separate a private file, a publication and an offline save

Accepted on 2026-12-14. [0061](0061-desktop-file-access.md) replaces the manager requirement for desktop files.

Jo can play a personal recording without publishing it. Later a friend should be able to open one share without receiving Jo's private library key. A digest or a filesystem path alone supplies neither authority.

## Decisions

Use the [restricted application host](0030-local-application-authority.md) with separate Files and Viewer components. The trusted adapter uses the participant SDK and a configured manager policy for the [agent](0013-participant-signing-agent.md). Only that adapter handles user input, selected files, signatures and secrets. The local application interface carries display text, ephemeral row references and single action proposals. Pin each component separately from its developer signature.

Use named IDS collections for the private library, a protected key and the owner's share index. Seal file bytes under an independent random key. The owner signs [their exact payload](0032-ids-stream-references.md). Protect the library's descriptions and file keys with a random secret kept as an ordinary [private collection value](0017-private-collections.md) under agent custody. Keep plaintext match hashes in the encrypted installation cache. An authorized player uses the library schema without opening the share index.

Give each publication its own key and an encrypted ordered list of immutable streams. The publication identifies the original author evidence and the encrypted CAS root. An operator can sell the same blocks independently of the publisher. Keep the supplier selection with the buyer. A replacement description can reuse the stream and its key.

Use an [item reader](0025-item-readers.md) for a named recipient. Deliver a private link containing the item key separately after approval. For a transferable link, use a dedicated operator-admitted temporary signing identity, limit the IDS grant to one item and deadline, and include its disposable credential in the protected link file. This lets a guest redeem a link without a personal account. Every opening still goes to the IDS. Stop sharing by withdrawing the reader grants and retiring the publication. A copy of an already disclosed key cannot be recalled.

## Consequences

The participant home, host program, agent and operator remain trusted. Each app needs its own approval to use the selected persona. Protect link files as secrets. A holder of a transferable link can pass it on. A named reader still needs its own signing credential. The IRS can correlate the temporary identity's requests. Keep these identities separate from personal signing credentials and payment approvals.

The host keeps application-private work separate from the service cache. A [saved revision](0034-sandbox-storage.md) remains usable under the local authorization and key policy even if the current resource is unreachable. Its existence gives another sandbox no access to the resource.
