# 0021. Keep password input and reveal on a separately unlocked agent console

Accepted on 2026-12-13.

A participant can authorize an application to sign or retrieve an encrypted record without intending to show it a site password. A general plaintext reader would join these permissions. A CLI argument or an ordinary program response would leave additional copies.

## Decisions

Use separate random password collection keys with an independent passphrase, lock and idle timer. Keep protected key material under the local agent's protection. Never issue these keys to the [ordinary private value interface](0017-private-collections.md). Separate policy for management, storage and one-entry terminal reveal. Check the executable and the selected network and collection. Require the participant to confirm each sensitive operation. Take private fields at the agent and display a selected entry only on its controlling terminal. Give SDK callers opaque references and signed ciphertext evidence.

Use existing owner revisions, [reader grants](0018-private-readers.md), private values and provider handoff. Only a service accepting an owner signature changes the authoritative record. A generated password uses OS randomness. Saving a value makes no request to a website.

## Consequences

A service, caller with signing permission or program that receives a normal CLI result cannot open a password. A compromised trusted host, terminal or agent can still expose entries. A disconnected reader can retain earlier copies. Losing the last usable key and separate protection makes encrypted history unreadable. A key-only backup cannot replace a database.
