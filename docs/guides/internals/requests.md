# 6. Anatomy of a request

[How the Trust Protocol works](README.md) · [Previous · Connections](connections.md) · [Next · Authorization](authorization.md)

Jo opens the link to Friday’s directions. It names Mira, her notes collection and an item, and asks for the format `personal/note/1`. Where should Jo send his request? By the time he sees “Meet at the orchard”, he will have checked two answers to “Who keeps Mira’s notes?” Both can be valid even when they disagree.

## What travels on a circuit?

A request pairs an **interaction pattern** with a body defined by the [service profile](services.md). The profile tells the recipient which operation the body asks for and what counts as success.

| Pattern | Example at the IDS | What comes back |
| --- | --- | --- |
| Query | Read the current Friday item | A signed record with evidence, or a refusal or unavailable result |
| Command | Submit Mira’s signed correction with the expected previous revision | The exact reference of the accepted revision, or a refusal |
| Subscribe | Start a snapshot of changes to Friday, then poll from the returned cursor | A place to resume and subsequent notices, with snapshot contents subject to read permission |

Each encrypted message carries five fields, in order. The **circuit** identifies the conversation. The **sequence** numbers requests from one on that circuit. The **pattern** is `Query`, `Command` or `Subscribe`. The **reply** flag is false for a request and true for its answer. The **body** carries the operation or outcome.

The service expects the next request number. Its reply echoes the circuit, sequence and pattern. A delayed answer to request 1 cannot satisfy request 2. A new circuit starts its own sequence. Recovering a lost command outcome across a reconnect depends on the [operation’s retry rule](consistency.md).

## Find the provider

Jo has selected Home and verified that its GUID matches the network in the link. He trusts the network key from his attachment. He opens a circuit to the Identity Resolution Service (IRS) under `identity-directory/1` and requests a private `ResolveCollection` lookup.

The following examples show the meaning of the fields. Names stand for identifiers, and signature details are omitted. The [signed statement format](signed-statements.md) describes how the actual messages encode the evidence.

```text
Jo → IRS    Query, ResolveCollection
            nonce         fresh for this request
            subject       Mira
            collection    notes

IRS → Jo    Signed resolution
            request       digest of this lookup
            credential    Mira and her current public key
            credential revision   2
            assignment    notes → cooperative IDS and its access point
            assignment revision   3
```

The IRS learns which collection Jo wants to locate. The item key stays out of this question. The IRS checks Jo’s lookup permission. The network’s signed answer, `irs/resolution/1`, binds the credential and assignment to the same lookup. Jo verifies its signature, subject, collection and request digest. The fresh nonce keeps an earlier answer about the same collection from satisfying this request.

The two revision counters advance independently. Changing Mira’s key affects her credential. Moving just her notes changes their assignment. See [directory evidence](../../protocols/authorization.md#directory-evidence) for the complete fields, including how a credential lookup differs from this collection lookup.

## Put the item on the wire

Jo opens a separate circuit to the cooperative’s Identity Data Service (IDS) under `ids/2`. He sends the item address. His application keeps the expected schema and any exact revision pin for checking the result.

```text
Jo → IDS    Query, Read
            item          owner Mira, collection notes, key Friday

IDS → Jo    Current item
            metadata      signed record, original lookup,
                          signed resolution and acceptance receipt
            data          how to retrieve any separate bytes
```

The IDS checks that it still serves the collection and that the collection is active. It checks Jo’s right to read this item before reporting whether the key exists. A caller who lacks that right cannot use a missing-item answer to test guesses about Mira’s notes.

For an ordinary short note, the text is inside the signed record. For a larger work, the response can identify a source for further requests. The record tells the reader how to check those bytes. See [how data is organized](data.md).

## Why there are two answers

Suppose Mira wrote the note before changing her key and moving to the cooperative. The cooperative has the original evidence. Jo checks four pieces together.

| Evidence | What Jo checks |
| --- | --- |
| Original lookup | It names Mira and her notes collection. |
| Original signed resolution, `irs/resolution/1` | Home signed the answer to that exact lookup. Its assignment matches the current one or has an earlier revision for this same collection. |
| Mira’s signed record, `ids/record/2` | The owner key recognized at acceptance verifies the signature. The item and value schema match Jo’s link. |
| Provider receipt, `ids/accepted/1` | The IDS named in the original resolution signed the digests of both the signed record and the signed resolution. |

The fresh answer sent Jo to the cooperative. The earlier answer might name the workshop’s old IDS. That is whose signature must verify the receipt. An earlier assignment revision can explain a different provider. Two different assignments at the same revision fail the check.

Finally, an [exact link](identifiers.md#pin-one-revision) also requires the revision and signed record digest to match. If Mira has since corrected the directions, a perfectly genuine newer note can fail that test. A stable link lets Jo follow the correction.
