# 16. How two readers can check their agreement

[How the Trust Protocol works](README.md) · [Previous · Applications](applications.md) · [Next · Reading paths](README.md#reading-paths)

Reader and Gazette can show the same feed in different ways. To agree on what the publisher released, they need the same answers to more exact questions. Which bytes did the publisher sign? Which provider accepted them? Is the edition still public?

A **test vector** gives both readers the same data and a known result. The examples below use fixed test identities. They can be checked without contacting a live service.

## Check a schema against a value

Open the [identity and resource examples](../../../interop/identity_resources.json). Compare the fields named `document` and `event`.

| Evidence | Expected interpretation |
| --- | --- |
| `document` | A signed schema document under `ids/schema/1`. Its body defines `calendar/event/1` and requires a string called `title`. |
| `event` | A signed record under `ids/record/2`. Its body names `calendar/event/1` as the value schema. |
| `event.body.content.Document.definition` | Digest of the complete signed schema document, including the signature. |
| `event.body.content.Document.value` | The 18 UTF-8 bytes of `{"title":"Friday"}`. |

A calendar can accept that value. A numeric title would fail the schema even if the owner signed it correctly. Substituting a different signed definition with the same name fails the digest check even when both definitions accept the title.

## Check a public edition

In the [publication example](../../../interop/publications.json), the publisher calls the feed “Field notes”. It contains one entry with ID `opening`. The link happens to point back to the feed itself. A reader can display the entry without chasing the link forever.

1. **Address.** Compare `home` with the item and schema in `inline.body`. The network in the address must agree with the selected network. For this example use `authority` as the trusted credential.
2. **Content.** The document in `inline` contains 344 bytes. Check the length and SHA-256 digest against the inline commitment. Decode those bytes and compare the result with `document` and the indexed link.
3. **Acceptance.** In `proof.accepted`, verify the original lookup and signed resolution, the record and the storage receipt as in [signed statements](signed-statements.md). The reference of the signed record must equal `digest`.
4. **Release.** Verify the network’s `route` and the provider’s `observation` in `proof`. Both concern assignment revision 1. Release sequence 1 names revision 1 of the exact record verified above.

The SHA-256 digest of the compact signed envelope in `inline`, shown in hexadecimal, is

```text
13240205be3c17c15cf925dc9a3ca6c4e3b5a31087330360e0d85c56c0c04aa6
```

Hashing the 344 document bytes alone gives a different result. So does hashing the indented example file. The [signed byte conventions](../../protocols/authorization.md#signed-claims) specify the input.

## Check what a valid answer can establish

These observations were made at Unix second 1000 and expire at 1300. At second 1100 a reader allowing 120 seconds of cached evidence can use them if they agree with its saved history. A reader allowing only 60 seconds needs a new observation. At second 1300 the observations have expired for both.

A fresh request needs both authorities to answer the reader’s new challenge. The old proof can still support a historical check against an independently saved exact address. It cannot tell Jo whether the publisher suspended the edition this morning. See [public decisions and time](../../protocols/publications.md#directory-keys-and-time).
