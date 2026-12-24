# 0096. Share private channel history across signed applications

Accepted on 2026-12-24. Extends [local authority](0030-local-application-authority.md), [portable proposals](0058-portable-host-interface.md), [application permissions](0072-application-permissions.md), [public feed setup](0083-feed-setup.md), [network personas](0090-network-personas.md) and [author streams](0093-private-channels.md).

## Problem

Mira reads a workshop post in Reader and answers in Chat. Both need the same verified history and reading position. If the editor can choose a network, sign as Mira or reuse a public composer approval, an altered proposal can carry her words to a different audience.

## Decision

Keep the existing sandbox world. Use its intents, item references, entries and text proposal with distinct private schemas and signed operation permissions. Resources asks for local channel references. The host chooser opens one reference in an admitted handler. Bind private proposals to the live instance, network credential, persona, release and channel. Issue fresh references for replies, corrections and exact event actions. Check each use against host state. Treat an ordinary note, an edition and a private draft as separate operations even when they contain the same text.

The host asks before disclosing channel contents, saving an attachment or sending an event. For a send, show the authenticated audience and exact proposal in trusted controls. Recheck the signed terms on confirmation. Require the agent's independent channel signing permission and confirmation. Preserve a signed pending event before dispatch and reconcile the same operation on retry. Resolve an unknown outcome from the verified author stream. Require a separate confirmation before retiring a superseded proposal to encrypted local storage.

Keep verified sources, positions, pins and delivery state in a private space shared across the selected persona's handlers. The guest receives display text and opaque references. The host holds all service connections and keys. Keep source discovery separate from direct polling. A supplied local source list is a set of candidates. Only a current service decision authorizes reading or writing.

For a local photograph, let the participant supply a file to the trusted host. Offer a separate one-use draft reference for a new post. Consume the choice at review, even on cancellation. Show the filename, length, digest, audience and metadata risk in the host. Read and check the same bytes again after consent. Keep the path and bytes out of the guest. The event binds the encrypted file, so a retry can use the journal without reopening a local path.

## Consequences

A replacement reader can resume without the previous application's state. A reader that saw plaintext can misrepresent it. The host must distinguish trusted approval text from guest labels, and withdrawal cannot erase an earlier download. Existing hosts can omit optional channel operations. A host lacking required operations cannot launch Chat.
