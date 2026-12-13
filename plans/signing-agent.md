# Separate participant key custody from applications

Dragon can open two applications, let both use a network identity and approve a specific change without giving either application the signing seed. Stopping the agent stops new signatures. The IRS continues to recognize one signing credential per identity in each network.

The root, device, application and recovery key hierarchy is deferred. This work also leaves identity home pages and start pages alone. Keep the current provider and lab key installations separate from participant custody.

The [agent guide](../docs/applications/signing-agent.md) covers daily use. The [participant scenarios](../features/applications/tn.feature) and [independent process checks](../tests/architecture/agent.py) exercise this plan. The external signer test uses a separate software process with disposable lab keys. A physical token and a remote transport are outside the adapter contract tested here.

## 1. Define the signer boundary

- [x] Record the boundary and threat model in [ADR 0013](../docs/decisions/0013-participant-signing-agent.md). Follow the [participant client](../docs/decisions/0008-participant-client.md), [key recognition](../docs/decisions/0005-collection-resolution.md) and [authorization](../docs/decisions/0003-authorization-intent.md) decisions.
- [x] Accept a signer through the public SDK for circuit openings, collection calls, audit reports and both sides of routine rotation. Preserve the signed bytes and verify responses against the requested credential and exact statement.
- [x] Prove interoperability with an independent SDK client. Leave direct wallets available to existing providers and explicit lab fixtures.

## 2. Implement encrypted custody

- [x] Run a foreground Linux agent with a private Unix socket. Derive an encryption key using Argon2id with a fresh salt and protect the local vault with authenticated encryption. Use a fresh nonce and durable atomic replacement on every update.
- [x] Enter the passphrase at the agent console. Support initialization, unlock, lock, idle expiry, restart and changing the passphrase. Keep secrets out of arguments, environment variables, logs and responses. Document backup, lockout and memory limits.
- [x] Generate keys and import private wallet files inside the agent. Preserve existing named keys and per-network rotation retry behavior. Reject wrong passphrases, modified ciphertext, concurrent writers and duplicate names. Never remove or silently convert an existing wallet.

## 3. Apply policy and record decisions

- [x] Identify local applications independently of their requests. Deny unknown callers and unsupported statement types. Load operator-selected application policies with identity, operation and target restrictions. Require confirmation of sensitive requests at the agent's own console using details derived from the signed body.
- [x] Log decisions and request fingerprints locally without signing seeds, passphrases, full bodies or signatures. Refuse to release a signature when audit recording fails.
- [x] Allow a configured external signing program for a pinned public credential. Keep hardware and remote transport choices behind that adapter and verify every returned signature. Test with a separate process and a mismatched signer.

## 4. Use it from tn

- [x] Route participant key creation, import, registration, discovery, browsing, editing, schema signing, rotation and auditing through the agent. Expose status and lock. Never fall back to plaintext signing.
- [x] Update the [participant guide](../docs/applications/tn.md), SDK examples and executable walkthrough. Show a permitted request, a refused request and a confirmed one. Explain which powers remain with an application after circuit introduction.
- [x] Run independent process tests, the existing participant and key rotation scenarios, the two-provider walkthrough, interoperability vectors, formatting, Clippy, documentation, workspace tests and architecture checks. Check the new guides against a fresh directory.
