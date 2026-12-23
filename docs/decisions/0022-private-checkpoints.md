# 0022. Bind a private restore to a verified collection checkpoint

Accepted on 2026-12-13.

An owner can authenticate one encrypted record while missing a later edit or removal. A copy of a decryption key establishes nothing about completeness. Reusing signed records in a different collection would invalidate both signatures and authenticated addresses.

## Decisions

Use the existing IDS [signed checkpoint and complete history](../../crates/trust-protocol/src/resources/transfer.rs) as the unit of verification. For a bulk password backup, authenticate the checkpoint reference inside independent passphrase protection for the selected keyring. A key-only package authenticates an absent checkpoint. Keep unwrapped keys and plaintext inside the [agent](../../runtime/tn-agent/src/secrets.rs).

Re-encrypt live heads into an explicitly selected empty collection. Preserve opaque item keys, assign fresh collection keys and nonces and require new owner signatures. Save the exact signed submissions for safe retry. Compare the accepted history with the copy before marking success. On rollover, recheck the cutoff and change local live references before marking the original alias read-only. Preserve exact references, signed links, the original assignment and its history.

## Consequences

The copy is an independent database. No permission or membership travels with it. The service can correlate opaque item keys. A cutoff proves a prefix. A participant must stop other writers during rollover and compare any independent later evidence before relying on a restored copy. A disconnected installation can continue to address the original. Use [handoff](../services/identity.md#move-a-collection-and-reopen-it) to retain a collection address while changing providers.
