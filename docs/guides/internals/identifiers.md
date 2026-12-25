# 1. Names, identities and addresses

[How the Trust Protocol works](README.md) · [Previous · Friday’s note](README.md#follow-fridays-note) · [Next · Cryptography](cryptography.md)

Mira and Jo each have a collection called `notes`. Both saved directions under the name Friday. Which Friday does [Mira’s invitation](README.md#follow-fridays-note) point to?

## Start with the address

A **resource address** tells the reader which item to request and how to interpret the result. Capital letters stand for the actual identifiers.

```text
ids://NETWORK/OWNER/COLLECTION/KEY?schema=personal/note/1
```

| Part | What it identifies | In the invitation |
| --- | --- | --- |
| `NETWORK` | The network whose authority the reader selects | The workshop |
| `OWNER` | The subject who owns the collection | Mira |
| `COLLECTION` | A collection under that owner | Her notes |
| `KEY` | One item in that collection | Friday’s directions |
| `schema` | The expected format and meaning of the value | Version 1 of the personal note format |

The first three identifiers are **GUIDs** (globally unique identifiers). Each occupies 16 bytes. A link displays each byte as a pair of hexadecimal digits, with hyphens separating groups. The workshop example’s notes collection has the identifier `ab5aa970-74c4-54a0-6320-57e704220d9a`.

The **item key** is a 32-byte name, written as 64 hexadecimal digits. It gives no power to sign or decrypt anything. Even if Mira and Jo choose identical collection identifiers and item keys, their owner identifiers distinguish the two notes.

## Where does the request go?

Jo already trusts a particular [network credential](identity.md), a network GUID paired with a public verification key. A qualified address must match the selected network GUID. A relative address begins `ids:OWNER/COLLECTION/KEY` and uses the network Jo selected. Neither form supplies a trusted public key.

The Identity Resolution Service (IRS) uses the owner and collection identifiers to find the responsible Identity Data Service (IDS). The address leaves out the provider, machine and application. A [move to another provider](../../protocols/authorization.md#verify-a-collection-handoff) changes the directory’s answer and leaves the link intact. Access at the new provider still needs approval.

## Pin one revision

A **stable link** asks for the current value of that item under the expected [schema](data.md). Mira changes “Meet at the orchard” to “Meet at the north gate”. Her original link now leads to the correction.

An **exact link** adds a positive revision number and the SHA-256 digest of the [entire signed record](signed-statements.md).

```text
ids://NETWORK/OWNER/COLLECTION/KEY?schema=personal/note/1&rev=1&digest=DIGEST
```

If Jo approved revision 1 for printing, he can use the exact link to detect a substitution. Even a correctly signed revision 2 fails that comparison. To print the original after a change, somebody must have kept a copy.
