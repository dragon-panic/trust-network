# 13. How a client finds a service

[How the Trust Protocol works](README.md) · [Previous · Recovery](recovery.md) · [Next · Service profiles](services.md)

Jo wants to read Friday’s directions and check a printer’s proof of the orchard map. He knows the address of the note and the identity of the printer. Those lead to two different questions for the Identity Resolution Service (IRS).

## Start with a network

Before the first lookup, Jo needs a network credential he trusts and a way to reach the directory. Obtaining that starting point is called **attachment**. An invitation can carry both pieces. Jo can compare its fingerprint with the workshop in person. A link from a stranger cannot choose that authority for him.

**Enrollment** lets the network recognize a participant’s signing key. A service can answer a public question about a known identity without requiring the caller to enroll. A private collection lookup requires an admitted caller and permission for that collection.

## Choose the question

The two queries share a lookup shape. A fresh **nonce** distinguishes this question from every earlier one. Here the names stand for identifiers.

| What Jo knows | Question to the IRS | Signed answer |
| --- | --- | --- |
| The printer’s identity | `Resolve` with nonce, printer ID and a null collection | Current credential and revision, service revision and signed registrations |
| The address of Friday’s note | `ResolveCollection` with nonce, Mira’s ID and notes collection ID | Current credential and revision for Mira, plus that collection’s assignment |

Check the network signature, the digest of the original question and the identity named in the answer. A collection answer must name the requested collection. It leaves out the subject’s service registrations. A key lookup tells Jo nothing about the placement of Mira’s private notes.

## Read a service registration

The printer signs a registration under `irs/service-registration/1`. The network includes it in its own signed answer. The two signatures answer different questions. The printer offers a service. The network identifies the key it currently recognizes for that printer.

| Field | Meaning |
| --- | --- |
| `network`, `subject` | The network and the identity offering the service |
| `credential_revision` | Which recognized key revision the offer belongs to |
| `profile` | The exact agreement offered, for example `printer/proofs/1` |
| `methods` | Ordered ways to reach the service. Each has a method name and an endpoint. |
| `revision` | The order of this change among the subject’s registration changes |

Jo checks the registration signature and matches the network, subject, credential revision and profile. He chooses the first method his side supports and allows for this service. A service can change its endpoint without changing its identity. A replacement key requires fresh registrations.

When Jo follows the note link, the collection assignment already names the storage provider, its point of contact and an assignment revision. Even if a dozen printers and storage providers advertise the right profiles, only the assigned IDS can accept a new revision of Mira’s note.

## What if Jo has no printer in mind?

A [discovery service](../../protocols/permission-inventory.md#admission-lookup-and-publication) can offer `Find` under `discovery/1` to search listings by profile. Jo can compare candidates, choose one and check its registration. An optional signed descriptor can give him more detail about an offer.

Now Jo can [open a circuit](connections.md). His introduction names the service credential and profile he chose. The printer can still refuse his request for a particular proof. Discovering a business, reaching it and having a claim on its work are three different things.
