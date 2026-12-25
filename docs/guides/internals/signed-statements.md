# 3. Signed statements and verification

[How the Trust Protocol works](README.md) · [Previous · Cryptography](cryptography.md) · [Next · Identity](identity.md)

Three parties sign statements about Friday’s directions. Mira signs what she wrote. The network signs its answer about her key and storage provider. The provider signs a receipt tying that answer to the particular record it accepted.

## What does each signature cover?

A **statement** is what the signer asserts. Its **schema** specifies how to interpret its fields. An **envelope** carries three fields in order, `issuer` (the signer’s credential), `body` (the statement) and `signature`.

| Who signs | Statement schema | Body fields in order |
| --- | --- | --- |
| Mira | `ids/record/2` | `item`, `schema`, `revision`, `content`, then `inline` for an inline value |
| Network | `irs/resolution/1` | `request`, `credential`, `credential_revision`, `assignment`, `service_revision`, `services` |
| Accepting storage provider | `ids/accepted/1` | `record`, `resolution` |

Two schema names apply to Mira’s note. **`ids/record/2`** describes the statement every provider must understand to check the record. The **`schema`** field inside it names **`personal/note/1`**, the agreement between applications about the value’s meaning. A new edition of the note changes its revision without changing either format.

Here is Mira’s first record in readable terms, with the byte arrays abbreviated.

```text
item        Mira / notes / Friday
schema      personal/note/1
revision    1
content     Value containing the UTF-8 bytes of “Meet at the orchard”
inline      length 19, SHA-256 of those 19 bytes beginning ce8fac6b
```

The inline digest covers just the value. An [exact link](identifiers.md#pin-one-revision) covers the entire signed record. If Mira writes the same words under Saturday’s item key, the value digest stays the same and the record reference changes.

## Which bytes count?

The [signed JSON convention](../../protocols/authorization.md#signed-claims) uses two compact UTF-8 JSON encodings. The names in angle brackets stand for complete values.

```text
Signing input   ["trust-internet-lab/1","ids/record/2",<issuer>,<body>]
Envelope        {"issuer":<issuer>,"body":<body>,"signature":<signature>}
```

Mira signs the first sequence. Its fixed prefix and statement schema identify the intended use of her signature. The verifier knows which schema to expect from the operation and reconstructs that sequence. The second sequence is what the provider hashes to identify the signed record.

Keep fields in the specified order. The issuer carries `id` then `key`. Binary fields use arrays of unsigned decimal bytes. The [record encoding](../../protocols/authorization.md#signed-bytes-and-references) also fixes the order inside an item. Sorting keys or hashing a display copy with extra whitespace gives different bytes.

## How can Jo check the receipt?

A read returns the signed record, the original directory lookup, the signed resolution and the signed receipt. Jo can test how they fit together.

1. Verify the [directory answer](identity.md#verify-a-lookup) under the trusted network credential. Match its request digest to the original lookup for Mira’s notes.
2. Verify Mira’s record under the credential that answer recognized. Match the item and schema to the link. Check the length and digest against the value bytes.
3. Verify the receipt under the provider credential in that assignment. Its `record` and `resolution` fields must match the SHA-256 digests of the two signed envelopes.
4. Compare the accepting assignment with the [fresh assignment for this read](requests.md). A provider move can leave a receipt from an earlier assignment. If the link pins a revision, check both the revision and the record reference.

A signature by Mira alone says nothing about when the provider accepted her note. The receipt records which directory answer the provider relied on. That distinction matters the day she replaces her key.
