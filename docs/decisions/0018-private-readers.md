# 0018. Approve a scoped IDS reader separately from releasing keys

Accepted on 2026-12-13.

[ADR 0078](0078-runtime-tasks.md) allows separate listing and subscription decisions.

[ADR 0025](0025-item-readers.md) adds a separate single-item request.

A reader needs circuit admission, private lookup and permission to read records. A key holder can still read disclosed ciphertext after a grant expires. A generic signing interface would let an application request unrelated authority.

## Decisions

Keep [provider authorization](0003-authorization-intent.md) and [key custody](0017-private-collections.md) separate. Extend [agent management](0013-participant-signing-agent.md) with a typed request for one IDS collection. Derive the scope and the direct list and subscription rights locally. Require a manager rule and independent terminal confirmation of owner, reader, service, collection, rights and expiry. A withdrawal presents the original signed grant. Sign the exact reference under the current owner credential. Leave unrestricted grant signing unavailable.

Use the existing [grant and withdrawal statements](../protocols/authorization.md). Preserve an issuance for retries. Grant neither item operations nor submission. The client reads an authorized collection snapshot, which also works for a separately enrolled reader. Let the network operator decide private visibility and admission independently. Release only explicitly selected key versions through a separate recipient confirmation.

## Consequences

The service can withdraw a specific reader without replacing the owner's credential. Closing that grant leaves unrelated permissions intact, including the ability to locate an assignment. Withdrawing a grant cannot prevent signing through a separately copied owner key. A participant who needs separate revocation should keep a reader credential and avoid copying the owner key.
