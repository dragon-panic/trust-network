# 0015. Run a personal network under a local operator

Accepted on 2026-12-13. [ADR 0095](0095-named-networks.md) extends this setup to several local networks.

Mira wants to save a signed note while disconnected. An IDS alone cannot admit a new write. It needs a fresh answer from the authority that recognizes her signing key and assigned the collection. Embedding a directory in the participant would give an application access to the decisions it relies on.

## Decisions

- Compose the [Service Host](../../services/service-host) in a [local operator executable](../../tools/tn-node). The directory and circuit service share a network credential. The IDS runs in a separate process with an independent credential and home. Keep their wallets private to the operator account, available even when the [participant agent](0013-participant-signing-agent.md) is locked. The account, installation paths, sibling binaries and local storage are trusted.
- Give the participant a public attachment. Use a private local console for operator approval of signed registrations and initial assignments. The network credential is the proposed recovery signer. Require the participant to approve that choice in the signing terminal. Limit circuit permission to the directory and assigned IDS. A placement request supplies a subject and collection ID. Only the recognized owner can define the collection. Keep operator shutdown separate from participant requests.
- Preserve [recognition and handoff](0005-collection-resolution.md). Recheck the signed directory answer after enrollment. Derive the collection ID from its name before asking for placement. Resume a matching assignment through the ordinary owner definition operation. A different destination requires a handoff.
- Keep the [participant](0008-participant-client.md) dependent only on the SDK. Invoke installed siblings by path. Keep the operator's local setup and lifetime controls outside network service profiles.

## Consequences

The operator can start services without loading any participant key. Separate processes and owner-only files prevent accidental sharing between roles. They cannot defend against compromise of that OS account. Use encrypted storage for operator keys at rest. Operator backup needs the service histories and keys in addition to the participant vault. See the [operator guide](../applications/tn-node.md) and [scenarios](../../features/applications/personal_network.feature).
