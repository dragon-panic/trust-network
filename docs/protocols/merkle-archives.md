# Merkle editions

A reader with the root can check which ciphertext belongs at position 3,500. A reader with the key can also open that ciphertext. Only a complete read can establish that the resulting stream matches the publisher's signed digest.

## Sign a publication

Use the [IDS record signature](authorization.md#signed-bytes-and-references) under `ids/record/2`. The content is a single JSON variant named `MerkleV1`. The name selects the format below. Its fields in signing order are

| Field | Meaning |
| --- | --- |
| `payload` | Object with unsigned 64-bit `length` in bytes and `sha256` of the exact bytes submitted to the IDS, in that order |
| `root` | SHA-256 of the stored root node |
| `previous` | JSON null at revision 1, otherwise the SHA-256 of the entire previous signed record at this item |

Digests in JSON are arrays of 32 octets. Omit `inline`. The item, schema and positive revision come from the enclosing record. The IDS checks the predecessor at append and during history verification. The IDS accepts the submitted stream under the [usual item rules](../services/identity.md#read-signed-item-data). Its receipt attests to acceptance. Check the graph independently.

Seal private data **before** measuring, packing and submitting it. All three operations consume the same bytes. The IDS has those bytes. The Archive has an additional layer of encryption over them. Changing the supplier, tracker, route, fee or lease leaves both commitments intact. Changing the root requires a new signed revision even when the plaintext is identical.

## Encode the public tree

All addresses are SHA-256 of the complete stored object, with no other hash input. Each manifest node has an eight-byte header followed by exactly `count` entries. There is no padding. Integers are unsigned and multi-byte integers use network byte order.

| Offset | Bytes | Value |
| --- | --- | --- |
| 0 | 4 | ASCII `TNM1` |
| 4 | 1 | Mode 0 for 4,096 stored bytes per leaf or 1 for 262,144 |
| 5 | 1 | Height 0 points at data leaves. Heights 1 through 3 point at nodes one level lower. |
| 6 | 1 | Child count, 0 through 64 |
| 7 | 1 | Reserved, must be zero |
| 8 + 36i | 4 | Number of data positions under child i |
| 12 + 36i | 32 | Raw address of child i |

For a node at height h, fill each child from the left to 64^h positions before starting the next. Only the last child can be short. Every span is positive. The root uses the smallest height that fits. A short branch still descends through each level. All nodes in a stream have the same mode. Child spans sum to their parent's declared span. An empty stream has a height-zero root and zero children. A one-byte stream has a height-zero root pointing to one encrypted leaf. At 4,097 positions the root has spans 4,096 and 1. The final position has two single-child nodes below the root.

A stored leaf is a [CAS data block](../../crates/trust-cas/src/block.rs). Prefix the XChaCha20-Poly1305-IETF ciphertext and 16-byte tag with a fresh random 24-byte nonce. Use associated data `kerux-cas-v1`. The encrypted message contains a zero kind byte, a four-byte used length, the payload and zero padding. The usable capacities are 4,051 and 262,099 bytes. A leaf is always larger than the largest ordinary tree node (2,312 bytes). The public nodes carry no inline content, title, access rules, key or exact logical byte count.

## Check a path

Verify the record with a recognized publisher credential. Verify the selected exact link if present. Release [reader material](../../crates/trust-client/src/resources/data.rs) separately through a protected channel. Its JSON fields are `root` and `key`, each an array of 32 octets. Require the signed root before requesting any object. Use one fresh random key per newly encrypted stream. Never send reader material to the supplier.

1. Authenticate the root bytes by hash before interpreting the header. Require the ceiling of signed length divided by usable capacity to equal the root position count.
2. Divide each requested byte offset by usable capacity to find its position. Follow only overlapping spans. Check each child's hash against its authenticated parent before interpreting it. Count repeated hashes at each position. Strictly decreasing height rules out cycles.
3. Verify each requested leaf hash, size, authentication tag, kind, padding and used length. All but the last position must be full. Require the final length implied by the signed byte count. Emit only the requested bytes in order.
4. For a whole read, verify the total emitted length and SHA-256 against `payload`. Discard provisional output on failure. A successful partial read leaves whole-item verification false.

The [codec](../../crates/trust-cas/src/merkle.rs) limits expansion to 1,048,576 data positions and four manifest levels. A full traversal of an ordinary tree visits at most 16,645 nodes and one leaf per position. A single position needs at most four nodes and one leaf. The builder and reader retain one path and bounded block buffers without temporary files. The object source must bound incoming blocks to 262,144 bytes before allocation. The [Archive client](../../crates/trust-archive-client/src/lib.rs) checks the block length before retrieval.

A [supplier checking stock](../services/archive.md#check-local-merkle-stock) with access to the nodes can follow the graph without a key. The graph reveals ordering, approximate size and shared ciphertext. A single hash gives no reverse lookup of all containing graphs. Choose manifest distribution, tracker disclosure, peer admission, key release and purchasing separately. Use [opaque delivery](../services/identity.md#read-signed-item-data) when the graph itself is private.

## Join independent streams

Use [`merkle::join`](../../crates/trust-cas/src/merkle/join.rs) for one stream played in order. Give the builder two through 64 ordered pairs of child root and exact byte length. It reads the child roots and emits one parent. Each child is a nonempty independent stream or concatenation in the same mode. Repeated roots count at each occurrence. The total position limit remains 1,048,576. A child can have a short final block even in the middle of playback.

A concatenation uses the eight-byte header and 36-byte entries above with tag `TNC1`. The height field is a rank from 4 through 7. Builders use the greater of 4 and one plus the largest child rank or tree height. Require each child rank or height to be strictly smaller and each child to be valid as a root. Every entry gives the exact positive position total of the referenced child. The left-packing rule applies inside ordinary trees. Append a 32-byte commitment after the entries. The largest node is 2,344 bytes. A seek traverses at most four joins, four tree levels and one data block. Every visited node has at least one position beneath it, so the full walk visits at most eight times the position count in nodes.

Compute the commitment as SHA-256 of ASCII `archive/lengths/1`, a fresh random 32-byte salt and each ordered child byte length as an unsigned big-endian 64-bit integer. Protect the salt and lengths together. The commitment binds the offset calculation to the signed root without disclosing the exact boundaries to a supplier.

For joined editions serialize `merkle::Material` to JSON and pass it to `Edition::open`. It contains the signed `root`, a `boundaries` array of objects with `root`, `salt` and `lengths` for each authorized join, and a `streams` array of ordinary root and key pairs. The SDK accepts at most 4 MiB of material and 4,096 entries in total. Supply one entry per required root. Omit keys for parts the reader may not open.

Check the commitment, count and sum of lengths before selecting children. Each position contributes one through the mode's usable capacity in bytes. Subtract preceding lengths from offsets, recurse on intersecting children and apply the ordinary stream checks at each tree. A missing boundary opening or key on the requested path fails the read. Whole verification still covers the complete signed byte stream. [Tests](../../crates/trust-cas/src/merkle/tests.rs) cover a seek across nested, repeated children.

For a selectable bundle use a signed IDS `Document` with named relations to exact revisions. A curator can independently refer to a publication by exact or stable link. Resolving an entry, obtaining keys, retaining its bytes and approving execution are independent decisions. See the [package and correction trials](../experiments/merkle-archives.md#share-a-library-or-correct-a-recording).

## Interoperate

Regenerate the [signed vectors](../../interop/merkle.json) with `python3 interop/merkle.py`. The object map uses hex addresses and stored bytes. The fixture uses key octets 0 through 31, a repeated full leaf and a one-byte tail. Its fixed nonces are for test vectors only. Run `cargo test --locked --offline --test archive_vectors` for [offline verification](../../tests/integration/archive_vectors.rs). The [outside client](../../tests/architecture/consumer/src/merkle.rs) exercises a different tree with independent random nonces.
