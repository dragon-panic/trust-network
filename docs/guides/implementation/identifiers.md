# 1. Names, identities and addresses

[Reference implementation](README.md) · [Protocol](../internals/identifiers.md) · [Previous · Friday’s note](README.md#follow-fridays-note) · [Next · Cryptography](cryptography.md)

In [the workshop story](../start-here.md#where-do-the-directions-live), Mira keeps two notes together in a collection. Imagine Jo also keeps notes and calls his collection `notes`. Each of them puts directions under the name Friday. How does a computer tell the two notes apart?

## Start with the address

A **GUID** (globally unique identifier) is a name a computer can use. Here’s one from Mira’s notes.

```text
ab5aa970-74c4-54a0-6320-57e704220d9a
```

Each pair of digits represents one byte, a number from 0 to 255. The digits run from 0 to 9 and then a to f. This way of writing numbers is called **hexadecimal**. Ignore the hyphens and count the pairs. The computer stores 16 bytes.

Anyone can copy those bytes. The [identity model](../../design/trust-network-design.md#identity-authority-and-continuity) leaves each network responsible for deciding which claims it recognizes about the named subject.

Here is the shape of the stable link from [the opening experiment](README.md#follow-fridays-note). The capital letters stand for values.

```text
ids://NETWORK/OWNER/COLLECTION/KEY?schema=personal/note/1
              |__________|     |
                Collection     |
                |______________|
                       Item
```

[`Collection`](../../../crates/trust-protocol/src/resources.rs) pairs the owner’s identifier (the subject GUID) with a collection GUID. An `Item` adds a 32-byte **item key**, the name of one item inside that collection. This use of “key” is like a lookup in an index. It can’t sign a message or unlock an encrypted note.

Mira and Jo have different subject GUIDs. Even when their collection GUIDs and item keys match, their full item addresses differ. The storage service, called the Identity Data Service (IDS), checks the caller’s permission for the requested item.

[`ResourceAddress`](../../../crates/trust-protocol/src/resources/address.rs) adds an optional network and a typed `Link`. A relative form begins `ids:OWNER/…`. The caller selects a trusted network in either case. A qualified link also requires a matching network GUID. The **schema** names the format Jo’s application should expect. Here `personal/note/1` means version 1 of the personal note format. The provider’s identity comes from a fresh lookup, so a storage move leaves the link intact.

## Reproduce the collision

A **hash function** takes some input, such as the letters in Friday, and computes a number of fixed size called a **digest**. The same bytes always give the same answer. That makes a hash handy when two programs need to come up with the same item key without asking each other first.

[`Id::new`](../../../crates/trust-core/src/lib.rs) draws 16 random bytes and sets the UUID version 4 and variant bits. The same Rust type can also hold bytes selected by the caller. For ordinary named collections [the CLI](../../../runtime/tn/src/edit.rs) uses `Collection::named`. That takes the first 16 bytes of the SHA-256 digest of the UTF-8 name unchanged. The Friday example chooses the full digest of `Friday` as its item key.

```sh
python3 -B - <<'PY'
from hashlib import sha256
from uuid import UUID, uuid4

collection = UUID(bytes=sha256(b"notes").digest()[:16])
key = sha256(b"Friday").hexdigest()
for owner in (uuid4(), uuid4()):
    print(f"ids:{owner}/{collection}/{key}?schema=personal/note/1")
PY
```

Compare both lines with the driver’s link. You should recognize `ab5aa970-74c4-54a0-6320-57e704220d9a` and a key beginning `e21f3f37`. The application chose what to hash. Editing the directions changes neither digest. Adding a newline to `Friday` selects a different item.

## Choose the right equality test

The [core types](../../../crates/trust-core/src/lib.rs) give us a 16-byte `Id`, a 32-byte `Address` and a `Credential` containing an ID and a 32-byte public key. Several things look alike in a debugger.

| Question | Compare |
| --- | --- |
| Same subject on this network across a key change? | Subject GUID within the chosen authority |
| Same authority credential? | Both GUID and public key |
| Same key as the operator read over the phone? | SHA-256 of the public key bytes, displayed in hex |
| Same local storage namespace for a network pin? | `Credential::storage_key()` hashes the 16 raw GUID bytes followed by the 32 key bytes |
| Same value bytes? | SHA-256 of those bytes |
| Same signed record? | SHA-256 of the compact serialized signed envelope, including the signature |

Hashing the printable UUID or a JSON array instead of the raw bytes changes the result. When writing a cache, keep the selected authority in the key. Two operators can deliberately use the same GUID. [The operator chooses one peer](../../decisions/0100-peer-authority.md), and replacing that choice must keep the old records separate.

## Pin one revision

`tn address "notes/$key" --pin` adds `&rev=1&digest=…` for the original note. [`Link::Revision`](../../../crates/trust-protocol/src/resources.rs) carries an `Exact`. It binds the item, schema, positive revision and signed record digest. Use the stable link for directions that should follow corrections. Pin the edition that Jo approved for printing.

```sh
cargo test --locked --offline -p trust-protocol --lib qualified_and_relative_addresses_round_trip
```

Expect one passing test. It formats and parses both forms, with and without a network, and rejects an extra revision parameter. The parser requires the input to match its canonical rendering. [ADR 0011](../../decisions/0011-resource-links.md) explains the cost of an exact link when only the current edition is available.
