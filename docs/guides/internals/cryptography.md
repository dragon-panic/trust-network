# 2. Cryptography in the Trust Network

[How the Trust Protocol works](README.md) · [Previous · Identifiers](identifiers.md) · [Next · Signed statements](signed-statements.md)

Mira saves a signed note. Jo reads it an hour later, when Mira’s computer is off. Both requests used encrypted connections. Who could read the directions, and whose word does Jo have that they came from Mira?

```text
Mira’s client  ── encrypted circuit ──►  storage service
                                         keeps the signed text
Jo’s client    ◄── encrypted circuit ──  storage service
```

A **circuit** protects messages between two participants in a conversation. The Identity Data Service (IDS) is an endpoint of both conversations. It can read this ordinary note. Mira’s signature travels with the record from one conversation to the next.

## What travels with the record?

| Evidence | Shape | What Jo checks |
| --- | --- | --- |
| Digest | 32 bytes from SHA-256 | Do these bytes match the reference in the invitation or receipt? |
| Credential | Subject GUID and 32-byte public key | Did the selected network recognize this key for Mira when the IDS accepted the record? |
| Signature | 64 bytes from Ed25519 | Does the signature verify under that key for this particular statement? |

A **digest** is a fixed-size number computed from a sequence of bytes. Changing “north” to “south” changes the digest. Anybody who can edit the words can also calculate a new digest. Jo has a reason to rely on the digest in the [provider’s receipt](signed-statements.md) because he can verify who signed that receipt and what it covers.

## What protects a single conversation?

1. **Introduction.** Jo signs the network and service credentials, the circuit and service profiles, and a fresh 32-byte public key for receiving a secret. He keeps the corresponding private key.
2. **Welcome.** The service creates a 32-byte shared secret for the circuit. It seals the secret to Jo’s temporary public key and signs a reply containing the 80-byte sealed key, the circuit identifier and a reference to Jo’s signed introduction. Jo verifies the service’s signature and the request reference before opening the sealed key.
3. **Exchange.** Each side uses the shared secret to encrypt and authenticate its messages. A protected frame carries a fresh 24-byte nonce, a 16-byte authenticator and the encrypted message. The nonce distinguishes encryptions under the same key. The [request and reply rules](requests.md) check the circuit and sequence so an old reply cannot stand in for the next one.

Either endpoint has the shared secret. Jo therefore uses Mira’s signature to verify the author of a record even when the storage service delivers it over an authenticated circuit.

## Who can see the gate combination?

Mira can encrypt the value under a separate content key **before** signing and submitting it. The [private collection format](../../protocols/private-collections.md) binds the encrypted value to the item, revision context and key version. The IDS can verify the signed record and enforce its access policy without learning the combination.

Jo now needs permission to fetch the record and the right key to read it. If he loses that key, every signature can still check out while the gate stays locked.
