# 0010. Commit to portable schema documents in signed values

Accepted on 2026-12-12.

Two calendars may use the same versioned name for incompatible event formats. A new reader needs enough information to interpret a record even when the original publisher is offline. An item grant must not disclose a collection's other types. Sending entire definitions with a placement switch would expose this information to the directory too.

## Decisions

- Let an owner include signed schema documents in an immutable [collection definition](../../crates/trust-protocol/src/resources.rs). Use a small, bounded JSON Schema vocabulary and an opaque byte encoding. Names without documents retain their application-defined semantics.
- Require signed values under a documented schema to include the digest of the signed document. Check structure at admission and import. A reader checks the same digest, name and signature. A verified pin identifies a particular document and its signer. An application can additionally require a particular issuer.
- Allow an item reader to request only that item's schema. Transfer the complete definition privately with the history. The provider's checkpoint binds its hash and collection address. Only the checkpoint and import attestation go to the directory.

## Consequences

A reader can verify a pinned definition without a registry, even after a key change. A new definition requires another versioned name and a collection accepting it. Structural checks do not decide business rules. Portable definitions consume space and require shared bounds on validation work.
