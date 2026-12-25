# 10. Who can read the data

[How the Trust Protocol works](README.md) · [Previous · Data organization](data.md) · [Next · Consistency](consistency.md)

Jo has permission to read Friday’s directions. The operator of the Identity Data Service (IDS) can also read them. Both connections are encrypted, but the IDS is an endpoint on each. Mira wants to send Jo the gate combination without revealing it to the operator.

## Encrypt the value before signing

Mira keeps the combination in a separate collection. The only schema in its definition is `tn/private/1`. That tells an authorized reader how to open a sealed value. Its inner schema tells the reader how to interpret the plaintext.

```text
Mira       inner schema + combination
                      │
           encrypt with a collection key
                      │
           sign the outer record ──────► IDS checks signature,
                                         placement, access and revision
                                                      │
Jo         verify record and acceptance ◄─────────────┘
                      │
           decrypt with the matching key version
                      │
           check inner schema and value
```

The service uses the same [ordinary collection operations](data.md#which-service-handles-each-operation) under `ids/2`. It can accept or refuse a signed edit, issue a receipt and deliver a record without learning the combination.

## Inspect a sealed value

The signed `ids/record/2` statement carries the item address, outer schema, revision, content and inline commitment. Here is what the content’s value bytes contain, in order.

| Bytes | Visible field | Purpose |
| --- | --- | --- |
| 4 | Positive key version, most significant byte first | Select the collection key for this revision. |
| 24 | Fresh random nonce | Distinguish this encryption from others with the same key. |
| Variable | Ciphertext | Hide the inner schema and application bytes. |
| 16 | Authentication tag | Check that the encrypted value and its context belong together. |

Inside the encryption are one byte giving the length of the schema name, the name itself and the application bytes. For a seven-byte value such as `apricot` under `personal/note/1`, the sealed value is 67 bytes. The 15-byte name and seven bytes of text account for 22 of them.

The [private value encoding](../../protocols/private-collections.md#encoding) authenticates the outer schema, item address, expected previous revision and key version along with the ciphertext. For revision 3, the expected previous revision is 2. Copy the sealed bytes to another item or revision and authentication fails. Move the intact collection to a new provider and those fields stay the same.

Jo first checks the owner’s [signature and acceptance evidence](signed-statements.md). He checks the key version, verifies the tag, then checks the inner schema and validates the value. A genuine old revision can pass all those checks. Compare it with the latest verified revision and signed digest to catch a regression or a conflict.

## What can the provider still see?

The provider can observe the signer, collection and item identifiers, repeated requests, timing, sizes, revisions, key versions and removals. There is no padding. A new value with twice as many bytes tells the operator something about the edit.

Use random collection and item identifiers. A key derived from the word “Friday” is easy to recognize by trying the seven days of the week. Keep meaningful names, links and indexes inside the ciphertext. The price is that the provider cannot search for the gate name on Jo’s behalf.

## Withdraw what you can

Mira makes two separate decisions. She gives Jo permission to fetch ciphertext from the IDS and separately releases a key version to him. Someone with only the first can track authorized changes without reading the words. Someone with the key can open **every available value encrypted with that version**. That is why Mira put the combination in a collection of its own.

When Jo leaves, Mira [withdraws his grant](../../protocols/authorization.md#deliver-a-withdrawal) at the IDS, changes the collection key and writes a new combination. Unchanged records still need their earlier keys. Jo’s saved ciphertext and old key still work together. Someone must also change the combination on the gate.
