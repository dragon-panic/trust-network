# 0017. Encrypt private values before signing ordinary IDS records

Accepted on 2026-12-13.

Mira wants to keep her preferences on her laptop and later move them to a host she pays for storage. Encrypting the connection leaves that host able to read her preferences. Deriving a key from her signing credential would couple access to every application or installation that uses that credential.

## Decisions

Use [one opaque byte schema](../protocols/private-collections.md) and the existing [resource contract](0004-profile-resources.md). Seal a versioned inner type and its bytes with XChaCha20-Poly1305. Authenticate the stable item, expected revision, format and key version. A random 192-bit nonce avoids coordinating a persistent counter across restored copies. Location and route are absent so an authenticated handoff preserves every signature.

Keep one authoritative assignment per network. Local storage uses the owner's IDS. A hosted collection uses its assigned IDS. Opt-in offline caches hold encrypted revisions and pending signed changes. Only provider acceptance makes a pending revision authoritative. A backup is a checkpoint with an explicit cutoff.

Give the trusted agent independent random keys per collection and version, scoped locally to a pinned issuer. Gate their use separately from signing, with additional unlock and terminal consent for passwords. Locking the agent ends local key access. Share selected versions only after checking the recipient and the scope of all records they can open. Keep the owner's signing keys out of a reader grant. Back up decryption keys separately from data or include explicitly selected keys under independent protection.

## Consequences

The IDS can enforce [grants](0003-authorization-intent.md), signatures, sizes and conditional writes. Private indexes, validation and links belong on authorized clients. The signature still identifies the owner. Withdrawing access stops future service operations but cannot erase copies. Use new key material for future edits, replace any exposed passwords and retain earlier keys only as long as required to read older values. Losing the last key makes the associated data unreadable even for the network operator.
