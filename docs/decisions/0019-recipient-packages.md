# 0019. Bind transfers to a fresh recipient and an explicit selection

Accepted on 2026-12-13.

The [agent](0013-participant-signing-agent.md) protects the entire local inventory. Giving that inventory to a second installation to choose one key would reveal every other persona. The [IDS](0017-private-collections.md) can host ciphertext but has no authority to select a recipient.

## Decisions

Use a fresh single-use recipient key per short-lived request. Keep the private half inside the receiving agent's encrypted state. Bind a fresh symmetric package key to that recipient with a [sealed box](https://doc.libsodium.org/public-key_cryptography/sealed_boxes). Encrypt selected contents with authenticated request metadata. Compare fingerprints on both trusted consoles through an independent trusted channel. Anonymous encryption alone cannot identify the sender. Require the recipient to verify the exact package fingerprint before committing.

Keep [reader access](0018-private-readers.md) separate. For a reader, select a specific grant and collection key version. Carry neither owner signing capability nor unrelated key material. For a participant transfer, choose each persona, context, preference category and software key independently on the source. Exclude external signers, operator keys, device bindings, paths and future versions. A copied signing key works everywhere it is recognized. Prefer a separate reader when copies must be revocable independently.

Record consumption in the same encrypted agent transaction as the imported keys. Permit identical retries to finish local installation after interruption. Conflicting content, expiry, cancellation or an unknown recipient stops a fresh import.

## Consequences

This requires two trusted consoles and out-of-band comparison. Files and local channels can carry the same opaque bytes. Local approval grants no network membership or application authority. Revocation can protect future disclosures and cannot recall earlier plaintext.
