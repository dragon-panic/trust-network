# Verify a Trust Network application release

[Release decision](../decisions/0086-application-releases.md) · [Publish an application](../applications/publish-application.md) · [Portable host behavior](../architecture/host-interface.md)

Jo opens an exact link to Notes. Lee follows a photographer's recommendation. They have the same release if the SHA-256 of the **complete decoded bundle** agrees. The same component can have two different signed permission requests. Two Archives can supply the same release. A curator can change a recommendation without changing either installed copy.

Identify the application by the pair `network, subject` in its signed declaration. Pin the network credential independently. A title, a public key alone or a supplier address cannot identify an application across networks and key changes.

For [offline development](../decisions/0088-development-builds.md) the operator can approve the same bundle format with a private namespace GUID in `network` and a locally generated `subject`. This pair conveys no recognition. Participant admission still requires the pinned network, recognized signer and public release evidence.

## Signed bundle

Read a `.tnapp` as bytes. Offsets start at zero.

| Offset | Bytes | Meaning |
| --- | ---: | --- |
| 0 | 64 | Ed25519 signature |
| 64 | 4 | Unsigned little-endian declaration length N, 1–4,096 |
| 68 | N | Exact UTF-8 JSON declaration |
| 68 + N | `length` | One WebAssembly component, 8–1,048,576 bytes |

Sign the ASCII bytes of `tn-application-v1`, one zero byte, then the N declaration bytes. Use strict Ed25519 verification under `publisher`. Preserve whitespace and member order when verifying. Never regenerate the signed bytes from parsed values. The component starts with hex `00 61 73 6d 0d 00 01 00`. Check its exact length and SHA-256, including that header. Require end of input there. The maximum package size is 1,052,740 bytes.

Use an application signing key held outside the guest. The [ordinary signature domain](authorization.md#signed-bytes-and-references) for records, placement and public decisions cannot produce this code signature. A permission to submit an IDS record or release a public edition grants no signing operation over these bytes.

### Declaration

Reject duplicate or unknown fields. Use arrays of unsigned octets for GUIDs, keys, signatures and digests. An identifier matches `[A-Za-z0-9][A-Za-z0-9.-]{0,47}`. All fields below are required except where indicated. See the [parser](../../crates/trust-app-runtime/src/admission/declaration.rs) and [Notes declaration](../../applications/fixtures/notes.json).

| Field | Constraint |
| --- | --- |
| `network`, `subject` | Two nonzero 16-byte GUIDs, respectively the recognition network and enrolled application |
| `publisher` | 32-byte Ed25519 public key of that application |
| `sequence` | Positive unsigned 64-bit release number, increasing across rotation and recovery |
| `app`, `release`, `state` | Identifiers for the display name, version label and private state format |
| `description` | Up to 1,024 UTF-8 bytes of passive Markdown. Reject control characters except LF, also U+061C, U+200E–200F, U+2028–202E and U+2066–206F. |
| `length`, `sha256` | Component byte count and 32-byte SHA-256 |
| `interface`, `world` | Exactly `tn:host@1.0.0` and `sandbox` |
| `features`, `optional` | Arrays of required and optional feature identifiers. Up to 32 in total, unique across both. Declare `navigation` only as required. |
| `offers` | Up to 16 triples `[verb,input,result]`. Use `view`, `edit`, `create` or `pick`. Each schema position holds null or 1–128 ASCII bytes in 0x21–0x7e. |
| `permissions` | Required if either feature list mentions `text`, `library` or `applications`. Otherwise optional. |
| `list_on_open` | Optional unsigned 32-bit button ID. Requires the `library` feature and a declared `list-items collection` operation. |
| `inventory` | Optional signed [message inventory](../architecture/host-interface.md#application-messages), inside the same N bytes |

The permissions object contains `profile` equal to `application-runtime/1` and two arrays `required` and `optional`. Each entry is an exact pair `[operation,scope]`. Require the corresponding feature and at most one occurrence of each operation across the two lists. Reject unknown operations, even optional ones. Choose at most one of the two reads.

| Feature | Operation and scope |
| --- | --- |
| `text` | `read-snapshot snapshot`, `read-text selected`, `create-text collection`, `revise-text selected`, `return-reference result` |
| `library` | `list-items collection` |
| `applications` | `list-applications profile`, `review-application selected` |

Verify host compatibility and the actual [WIT world](../../guest-kit/wit-host/host.wit) separately. A valid signature can describe an unsupported component. The [host](../architecture/host-interface.md#signed-text-permissions) checks each proposed effect against these limits and current authority.

`list_on_open` identifies a button the host may activate once after a direct launch. It grants no access. The [Linux desktop](../../runtime/tn-app/src/desktop/dispatch.rs) checks that the button is present, all editable fields are empty and an existing rule permits listing. It skips this step on a one-time run or an invocation by another application. Only a `list-items` proposal can proceed from this activation. Reading a listed item is a separate operation.

## Public addresses and records

Use [canonical IDS addresses and public proofs](publications.md#addresses-and-statements). A stable release address has the form `ids://NETWORK/OWNER/COLLECTION/KEY?schema=tn/application-release/1`. An exact address appends `&rev=NUMBER&digest=HASH`. That hash covers the **signed IDS record**. Require the selected network. Resolve a stable address once for review and retain the resulting exact pin. A public lookup of an exact address requires the current public decision to serve that pin.

A content reference `sha256:HEX` uses the **bundle** digest, 64 lowercase hexadecimal digits. Supply a separate exact release address on the selected network and require both checks. There is no reverse search. First admission, including a one-time run, requires online verification.

Use the [ordinary signed record](../../crates/trust-protocol/src/resources.rs) in field order `item, schema, revision, content` under `ids/record/2`. An item contains `collection, key`, the collection contains `subject, collection`. A document uses the JSON variant `Document` with `definition` null, `links` an array of named relations and `value` the octets of compact UTF-8 JSON, at most 32,768 bytes. Each relation contains `name, target`. Preserve field order when signing records.

For the [application publisher](../../runtime/tn-app/src/releases/publish.rs), the collection GUID is the first 16 bytes of SHA-256 of ASCII `tn-applications`. Hash the literal UTF-8 item names below with SHA-256 for the keys. Substitute the lowercase bundle digest for D.

| Item name | Schema | Contents |
| --- | --- | --- |
| `descriptor` | `tn/application/1` | Document containing `network, subject` in that order and one `releases` relation. Its target is `Address` containing `item, schema` for an ordinary `tn/publication/1` feed owned by the same subject. |
| `feed` | `tn/publication/1` | Inline feed. The publisher keeps eight entries at most, newest first. Each ID is D. Its single reference named `release` carries the qualified exact release address. |
| `bundle/D` | `tn/application-bundle/1` | Revision 1 [MerkleV1](merkle-archives.md#sign-a-publication) with `payload` describing the encoded stream, `root` and null `previous`. The public release decision carries the reader material. |
| `release/D` | `tn/application-release/1` | Revision 1 release document as below |
| `latest` | `tn/application-release/1` | Successive release documents at a stable address |

The descriptor has a fixed location independent of the optional home publication. Check the descriptor's signed owner, value and exact link structure. The feed can live in another collection of that owner. Catalogs use ordinary publication references and separately verified [reviews](publications.md#addresses-and-statements). Distinguish the curator, reviewer, release record owner and code signer.

A [release document](../../runtime/tn-app/src/releases/delivery.rs) has one relation named `bundle`. Its target is `Revision` containing `item, schema, revision, digest` of the exact bundle record. Its inline value contains two fields in order.

1. `envelope` contains `signature` and `declaration` copied as octets from the bundle, then `bundle` containing `length, sha256` for the complete decoded bundle and `encoding` equal to `identity` or `packbits`.
2. `history` is the network-signed credential history below.

Verify the detached declaration immediately. Require the declared bundle length to equal 68 + N + the signed component length. The release record binds the digest and retrieval information. At this point the component is still unread.

## Recognition and continuity

Apply [fresh public verification](publications.md#directory-keys-and-time) separately to each selected record. Match the challenged IRS assignment, IDS observation, public decision, original resolution, accepted record and receipt. Check the record signature with the credential recognized at acceptance. Reject suspension or a different exact revision. Reading a listing requires no Archive order.

The application obtains [key history](../../crates/trust-protocol/src/resolution/history.rs) for its own subject with a new challenge and checks the returned challenge. Verify the network signature under `irs/key-history/1` over the ordinary statement with body `challenge, initial, registration, recovery, changes`. Credentials contain `id, key`. Start with `initial` at revision 1. The `registration` digest identifies the original signed enrollment.

* Check at most 16 changes. Each contains `approval, possession`, two signatures under `irs/key-change/1` over identical `network, previous, next, expected_revision` fields. Require the selected network, current credential and revision, the same GUID and a different key. Verify possession by the next key and approval by the previous one or the designated recovery credential. Advance one revision.
* Require `recovery` to be null unless recovery was used. Then require the original registration signed by `initial` under `irs/registration/1`. Verify its digest, network and recovery designation.
* Require the final credential to equal the declaration's `subject, publisher`. Obtain a separate fresh IRS recognition for the application GUID. An older key needs proof of original IDS acceptance under that exact credential and revision. Match the original signature, raw declaration and complete bundle commitment. A new listing by another party alone cannot supply this evidence.

For a successor require current recognition, the same initial credential and enrollment digest, and a chain extending the verified changes and observed keys. See [lineage verification](../../runtime/tn-app/src/lineage.rs). A saved proof supports historical verification offline. It cannot establish current recognition for an update.

Track public assignment and release-decision history independently of application sequence. A newer listing can still recommend older code. Group matching application and bundle digests while retaining recommendations. Treat two digests at one sequence as a conflict. Stale, suspended or conflicting sources cannot authorize automatic activation. A subscription authorizes checks within its approved contact scope. Activation needs a separate decision.

## Delivery and publication order

After approval, verify the exact bundle record and root-bound reader material. Use a selected Archive and check all objects, including cache hits, through the [Merkle reader](merkle-archives.md#check-a-path). Limit the encoded stream to 1–1,060,965 bytes and the application reader to 4,096 object requests. Verify the entire encoded payload length and SHA-256 before decoding.

* `identity` carries the bundle unchanged.
* For [`packbits`](../../runtime/tn-app/src/releases/encoding.rs), read an unsigned control byte C. For 0–127 copy the next C + 1 bytes literally. Reject 128. For 129–255 repeat the following byte 257 − C times. Hex `fe 41 01 42 43 fd 44` decodes to ASCII `AAABCDDDD`.

Check every packet against remaining input and expected output **before** extending the buffer. Consume all input. Require the exact decoded length and bundle SHA-256, identical signature and declaration bytes and a valid signed bundle. Discard partial results on failure.

The publisher stages the ciphertext and reader material, obtains retention, submits and publicly releases the delivery, then submits and releases the immutable listing. Read the exact listing and fetch the complete bundle from the Archive with an empty cache before advancing latest or feed. Keep the original instructions for independent recovery of submission, public release and each optional announcement. A new retention agreement can place the same objects at another supplier without changing the release. See the [publisher commands](../applications/publish-application.md).

## Independent verification vector

Run `python3 -B tests/fixtures/applications/verify.py` with OpenSSL 3. The [verifier](../../tests/fixtures/applications/verify.py) reads [Notes 1.2.0](../../applications/fixtures/notes.tnapp), sequence 3, directly. The fixture public key is `d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a`. The trailing LF in the example JSON file lies outside the signed declaration.

| Input | Bytes | SHA-256 |
| --- | ---: | --- |
| Declaration | 957 | `b613d70fd114c0af2829bc95a27ddf06412fbbff2ab07867366602585f58c1e3` |
| Signed message | 975 | `6c6a3d5dd48583f5b936858d443e34080fc90f8825ed7f897366a3f783d60634` |
| Component | 74,806 | `a660ebd362bba95045caacd7b677cfb794e63b65e28bad3b30a6a801017b3325` |
| Bundle | 75,831 | `e3f1924d4dbcaf27da2dd20daa5532342b13ca0aa493b92c24b99df27addd15f` |
| [Read-only bundle](../../applications/fixtures/notes-readonly.tnapp) | 75,699 | `79f04e4347ef67a40e679efe7f164fff6a62fd88f4c032164b86d33a1788e245` |

The verifier rejects a changed key, domain, sequence, permission, whitespace or component. Both fixtures separately verify over the same component. Publishing them as successors with the same identity and sequence would conflict.
